"""Pure timing analysis. All timestamps share Windows QPC nanoseconds."""

from bisect import bisect_left
from collections import defaultdict
import csv
import math
from statistics import median

MS = 1_000_000


def matched_moves(record, calibration, path):
    """Match Chromium's coalesced samples to this drag, never to the desktop cursor."""
    cursor = 0
    events = []
    for handler, moves in record["moves"]:
        at = calibration["offset_ns"] + round(handler * MS)
        for t, x, y in moves:
            for j in range(cursor, len(path)):
                post, px, py = path[j]
                if post > at + MS:
                    break
                if max(abs(x - px), abs(y - py)) <= 1:
                    cursor = j + 1
                    events.append((post, at, t, handler))
                    break
    return events


def distribution(values):
    if not values:
        return {"n": 0}
    ordered = sorted(values)

    def p(q):
        return round(ordered[math.ceil(q * len(ordered)) - 1], 3)

    return dict(
        n=len(values),
        median=round(median(values), 3),
        p95=p(0.95),
        p99=p(0.99),
        maximum=round(ordered[-1], 3),
        over100=sum(v > 100 for v in values),
    )


def visible_changes(frames, posts, end, threshold, handlers=None):
    """First completed readback in a quiet, isolated region.

    WGC may timestamp frames for a future refresh. Use the actual QPC
    observation for latency. Keep the WGC timestamps for cadence only.
    """
    changes = [f["observed_ns"] for f in frames if f["changed"] >= threshold]
    values = []
    missing = noisy = 0
    for post, deadline in zip(posts, posts[1:] + [end]):
        index = bisect_left(changes, post)
        if index and post - changes[index - 1] < 40 * MS:
            noisy += 1
        elif index == len(changes) or changes[index] >= deadline:
            missing += 1
        elif handlers is not None and not any(post <= h <= changes[index] for h in handlers):
            noisy += 1
        else:
            values.append(round((changes[index] - post) / MS, 4))
    return dict(values=values, missing=missing, noisy=noisy)


def read_trace(path):
    events = defaultdict(list)
    with path.open(encoding="utf-8", newline="") as src:
        for tag, start, end, *detail in csv.reader(src):
            if tag == "lost":
                raise ValueError(f"Trace overrun ({detail[0]} events)")
            if tag == "frame":
                detail = list(map(int, detail))
            events[tag].append((int(start), int(end), detail))
    for rows in events.values():
        rows.sort()
    if not events["frame"]:
        raise ValueError("No presented GPUI frames")
    return events


def match(events, posted):
    """Match one sent character, WM_CHAR, composer change and subsequent draw.

    WS/IME actions, selection tests and startup stay outside typing blocks.
    Each marker must be *inside* the corresponding window dispatch. Multiple
    changes may share a submitted frame. Never substitute a stale pending draw.
    """
    starts = [r[0] for r in events["char"]]
    edits = [r[0] for r in events["edit"]]
    draws = [r[0] for r in events["frame"]]
    pairs = []
    prev = -1
    for sent in posted:
        ix = max(prev + 1, bisect_left(starts, sent))
        if ix == len(starts):
            raise ValueError("Missing WM_CHAR")
        prev = ix
        received, returned, _ = events["char"][ix]
        change = bisect_left(edits, received)
        if change == len(edits) or edits[change] > returned:
            raise ValueError(f"Character {ix} has no matching composer change")
        changed = edits[change]
        frame = bisect_left(draws, changed)
        if frame == len(draws):
            raise ValueError("Missing submitted frame for final edit")
        draw, submit, detail = events["frame"][frame]
        pairs.append(
            dict(
                sent=sent,
                frame=frame,
                queue=(received - sent) / MS,
                change=(changed - received) / MS,
                schedule=(draw - changed) / MS,
                render=(detail[0] - received) / MS,
                submit=(submit - received) / MS,
                total=(submit - sent) / MS,
            )
        )
    return pairs


def interval(events, start, end, pairs=()):
    """Summarize only actual observations. Sparse frame intervals are not stalls."""
    stats = {}
    for key in ("queue", "change", "schedule", "render", "submit", "total"):
        stats[key] = [round(r[key], 4) for r in pairs if start <= r["sent"] < end]
    counts = defaultdict(int)
    allocations = defaultdict(int)
    durations = defaultdict(list)
    frames = events.get("frame", [])
    draws = [f[0] for f in frames]
    actions = {
        "switch_tab",
        "open_tab",
        "stop_agent",
        "toggle_drawer",
        "toggle_agents_overview",
        "on_url_input_changed",
        "wheel",
        "paste",
        "set_dark_mode",
        "toggle_tool_call_expanded",
    }
    for tag, rows in events.items():
        for at, until, data in rows:
            if at < start or at >= end:
                continue
            if tag == "skip":
                counts["skip_" + data[0]] += 1
                continue
            counts[tag] += 1
            if len(data) == 1 and data[0].isdigit() and int(data[0]):
                allocations[tag] += int(data[0])
            if tag == "frame":
                draw_end, present, dirty, layout, prepaint, paint, invalidations, refresh, signal = data
                for name, value in [
                    ("draw", draw_end - at),
                    ("dxgi", until - present),
                    ("layout", layout),
                    ("prepaint", prepaint),
                    ("paint", paint),
                ]:
                    durations[name].append(value / MS)
                counts["invalidations"] += invalidations
                counts["over_budget"] += int(until - at > (refresh or 16_666_667))
                if dirty:
                    durations["dirty_to_submit"].append((until - dirty) / MS)
                if signal:
                    durations["signal_to_draw"].append((at - signal) / MS)
            if tag == "view":
                durations["self_" + data[2]].append(int(data[0]) / MS)
            if tag in actions:
                # Time from the actual control handler, excluding the driver's
                # dwell between button-down and button-up and verification I/O.
                index = bisect_left(draws, until)
                if index < len(frames):
                    durations[tag + "_to_submit"].append((frames[index][1] - at) / MS)
            durations[tag].append((until - at) / MS)
    # Keep samples for frame/action percentiles and counts/total cost for hot methods.
    for key in (
        "frame",
        "draw",
        "layout",
        "prepaint",
        "paint",
        "dxgi",
        "task",
        "switch_tab",
        "dirty_to_submit",
        "signal_to_draw",
        "stop_agent",
        "on_url_input_changed",
    ):
        stats[key] = [round(x, 4) for x in durations[key]]
    for key in durations:
        if key.endswith("_to_submit") or key in (
            "chat_snapshot",
            "serialize",
            "persist",
            "app_status",
            "render_tool_result",
            "render_agent_panel",
            "render_tools_inspector",
            "handle_agent_event",
            "md_append",
            "md_replace",
            "rich_layout",
            "rich_prepaint",
            "rich_paint",
            "multiline_layout",
            "multiline_prepaint",
            "multiline_paint",
        ):
            stats[key] = [round(x, 4) for x in durations[key]]
    return dict(
        start_ns=start,
        end_ns=end,
        seconds=round((end - start) / 1e9, 5),
        metrics={k: distribution(v) for k, v in stats.items() if v},
        samples={k: v for k, v in stats.items() if v},
        counts=dict(counts),
        requested_bytes=dict(allocations),
        work_ms={k: round(sum(v), 4) for k, v in durations.items() if v},
        work_max_ms={k: round(max(v), 4) for k, v in durations.items() if v},
    )


def summarize_memory(samples, start, end):
    selected = [s for s in samples if start <= s["at"] < end]
    if not selected:
        return {"n": 0}
    result = {
        "n": len(selected),
        "available_min": min(s["available"] for s in selected),
        "cpu_pct": round(median(s["cpu_pct"] for s in selected), 1),
    }
    for key in ("host_3d", "child_3d", "pages_in_sec", "sample_ms"):
        values = [s[key] for s in selected if key in s]
        if values:
            result[key + "_median"] = round(median(values), 2)
            result[key + "_max"] = max(values)
    if "host_faults" in selected[0] and "host_faults" in selected[-1]:
        result["host_fault_delta"] = selected[-1]["host_faults"] - selected[0]["host_faults"]
    for name in ("host", "webview", "agent"):
        for suffix in ("_rss", "_private"):
            key = name + suffix
            result[key + "_max"] = max(s[key] for s in selected)
            result[key + "_last"] = selected[-1][key]
        if len(selected) > 1:
            cpu = selected[-1][name + "_cpu"] - selected[0][name + "_cpu"]
            dt = (selected[-1]["at"] - selected[0]["at"]) / 1e9
            result[name + "_pct_core"] = round(cpu * 100 / dt, 2) if cpu >= 0 else None
    return result
