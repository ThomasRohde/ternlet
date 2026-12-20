"""Optional, separate V8 collection pass in a newly launched test browser."""

from time import perf_counter_ns

from metrics import MS, distribution


class Collections:
    """Reduce only renderer-main GC spans. Never write CDP event payloads."""

    def __init__(self, page):
        self.events = []
        self.main = set()
        self.page = page
        align = []
        for _ in range(6):
            start = perf_counter_ns()
            response = page.call("Performance.getMetrics")
            end = perf_counter_ns()
            ticks = next(v["value"] for v in response["metrics"] if v["name"] == "Timestamp")
            align.append((end - start, (end + start) // 2 - round(ticks * 1e9)))
        self.roundtrip, self.offset = min(align)
        page.trace_events = self.consume
        page.call(
            "Tracing.start",
            transferMode="ReportEvents",
            traceConfig=dict(
                recordMode="recordUntilFull",
                excludedCategories=["*"],
                includedCategories=["v8", "disabled-by-default-v8.gc"],
            ),
        )

    def consume(self, events):
        for e in events:
            if e.get("ph") == "M" and e.get("name") == "thread_name":
                if e.get("args", {}).get("name") == "CrRendererMain":
                    self.main.add((e["pid"], e["tid"]))
            if e.get("ph") != "X" or not e.get("dur"):
                continue
            if "gc" not in e.get("name", "").lower() or "v8" not in e.get("cat", ""):
                continue
            start = self.offset + round(e["ts"] * 1000)
            self.events.append(((e["pid"], e["tid"]), start, start + round(e["dur"] * 1000)))

    def finish(self, blocks):
        self.page.call("Tracing.end")
        complete = self.page.wait("tracingComplete")
        if complete.get("dataLossOccurred"):
            raise ValueError("V8 trace overflow")
        if not self.main:
            raise ValueError("Cannot identify the renderer main thread")
        spans = merge((a, b) for thread, a, b in self.events if thread in self.main)
        for block in blocks.values():
            start, end = block["start_ns"], block["end_ns"]
            values = [(min(b, end) - max(a, start)) / MS for a, b in spans if a < end and b > start]
            block["gc"] = dict(spans=distribution(values), total_ms=round(sum(values), 3))
        return dict(
            renderer_main_threads=len(self.main),
            total_intervals=len(spans),
            trace_half_roundtrip_ms=round(self.roundtrip / 2e6, 3),
        )


def merge(intervals):
    """Nested V8 phases belong to one pause, not separate time budgets."""
    result = []
    for a, b in sorted(intervals):
        if result and result[-1][1] >= a:
            result[-1][1] = max(b, result[-1][1])
        else:
            result.append([a, b])
    return result
