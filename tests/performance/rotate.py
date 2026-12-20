"""Measure real pointer drags on the same disposable bicycle across hosts."""

import argparse
from bisect import bisect_left
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, nullcontext
import math
from time import perf_counter_ns as now, sleep

import bench
from bench import native, gui
from capture import observe
import metrics
from metrics import MS, matched_moves
import scene
import viewport
import workloads


def gaps(times):
    return [round(b - a, 4) for a, b in zip(times, times[1:])]


def summarize(record, frames, calibration, bounds, path, paused):
    """Distinguish animation cadence from a single visible response to a move."""
    start, end = bounds

    def ts(v):
        return calibration["offset_ns"] + round(v * MS)

    def inside(t):
        return start <= t < end

    def distribution(seq):
        return metrics.distribution([round(x, 4) for x in seq])

    raf = [t for _, t in record["raf"]]
    sent = [t for t, _, _ in path if inside(t)]
    matched = [row for row in matched_moves(record, calibration, path) if inside(row[0])]
    pointers = [(event, handler) for _, _, event, handler in matched]
    handlers = sorted(set(h for _, h, _, _ in matched))
    witness = [f for f in frames if inside(f["observed_ns"])]
    changes = [f["frame_ns"] for f in witness if f["changed"] >= 10]
    visible = []
    misses = noisy = 0
    if paused and frames:
        # The bike is stationary except for these isolated moves. A noisy
        # baseline or an overlapping response can't identify a specific input.
        visible_stats = metrics.visible_changes(frames, sent, end, 10, handlers=handlers)
        visible = visible_stats["values"]
        misses, noisy = visible_stats["missing"], visible_stats["noisy"]
    latency = [raf[i] - t for _, t in pointers if (i := bisect_left(raf, t)) < len(raf)]
    return dict(
        seconds=round((end - start) / 1e9, 4),
        sent=len(sent),
        delivered=len(matched),
        callbacks=len(handlers),
        issued_to_handler_ms=distribution((at - post) / MS for post, at, _, _ in matched if at >= post),
        presentation_changes=len(changes),
        missing=misses,
        noisy=noisy,
        long_tasks=distribution(t for at, t in record["tasks"] if inside(ts(at))),
        raf_ms=distribution(gaps([t for t in raf if inside(ts(t))])),
        dispatch_ms=distribution(h - t for t, h in pointers),
        handler_to_raf_ms=distribution(latency),
        change_gap_ms=distribution(gaps([t / MS for t in changes])),
        capture_gap_ms=distribution(gaps([f["frame_ns"] / MS for f in witness])),
        capture_timestamp_lead_ms=distribution((f["frame_ns"] - f["observed_ns"]) / MS for f in witness),
        visible_samples_ms=visible,
        visible_ms=distribution(visible),
    )


class Trial:
    def __init__(self, args):
        self.args = args
        self.root = native.folder(args.name)
        self.root.mkdir(parents=True)
        self.output = {"config": vars(args), "blocks": {}}
        self.app = args.build not in ("chrome", "edge")
        self.stream = args.work == "stream"
        self.detailed = args.work == "detail"
        self.run = bench.Run(
            argparse.Namespace(
                case="stream" if self.stream else "idle",
                version="candidate",
                entries=152,
                calls=71,
                seconds=args.seconds,
                parts=4,
            ),
            self.root,
        )
        self.events = None

    def prepare(self, stack):
        if self.app:
            self.run.prepare(stack)
            self.w = self.run.fixture
            profile = self.run.profile
            settings = native.read(profile / "settings.json")
            if not self.stream:
                self.server = scene.start(self.root / "model", detailed=self.detailed)
                stack.callback(self.server.server_close)
                stack.callback(self.server.shutdown)
                settings["directApi"]["baseUrl"] = self.server.base_url
                native.write(profile / "settings.json", settings)
            landing = self.w.tabs[0]["url"]
            native.write(self.root / "fixture.json", dict(sites=[landing]))
            exe = bench.ROOT / "target/perf-build" / self.args.build / "ternlet.exe"
            self.ui = self.run.ui = stack.enter_context(
                bench.launch(self.args.name, exe, not self.args.plain, True, True)
            )
            native.wait(lambda: self.w.state(0)["ready"], 18)
            self.page = viewport.Page(stack.enter_context(self.ui._fixture_page(landing)))
        else:
            self.w = stack.enter_context(workloads.start(self.root, ["idle"]))
            exe = viewport.EDGE if self.args.build == "edge" else viewport.CHROME
            self.ui, self.page = stack.enter_context(
                viewport.chromium(self.root, self.w.tabs[0]["url"], exe, self.args.adapter)
            )
        page = self.page
        self.evaluate = page.evaluate
        page.navigate()
        if not self.app:
            viewport.resize(self.ui, page, self.args.width, self.args.height)
            self.reader = viewport.Page(
                stack.enter_context(viewport.chrome_page(self.ui, (scene.URL, scene.studio.kinetic.APP)))
            )
            self.executor = stack.enter_context(ThreadPoolExecutor(max_workers=1))
        if not self.args.background:
            viewport.activate(self.ui)
        print("Preparing scene", flush=True)
        self.output["scene"] = scene.prepare(self.evaluate)
        if self.app and self.args.drawer:
            self.run.toggle()
        self.output["browser"] = page.call("Browser.getVersion")["product"]
        self.geometry = self.output["geometry"] = self.evaluate(viewport.SCRIPT)
        if self.args.adapter:
            device = self.args.adapter.split(":")[1]
            assert device.lower() in self.geometry["adapter"].lower(), self.geometry["adapter"]
        self.evaluate("window.__orbitTest.finish()")
        print(self.geometry, self.output["scene"], flush=True)
        if self.app and self.args.snap:
            self.ui.snap("bike")

    def snapshot(self):
        if self.stream:
            return self.w.state(0)
        return self.server.snapshot()

    def measure(self, label, trigger=False, switch=False):
        a = self.args
        page = self.page
        g = self.geometry
        before = page.probe()
        offset = page.calibrate()
        center_x = round(g["x"] + g["width"] * 0.5)
        center_y = round(g["y"] + g["height"] * 0.5)
        dpr = g["scale"]
        top = gui.GetClientRect(self.ui.hwnd)[3] - round(g["innerHeight"] * dpr)
        if self.app:
            top = round(76 * dpr)
        mouse = viewport.WindowMouse(self.ui, g, top) if a.native_mouse else page
        w, h = round(min(320, g["width"] * 0.86) * dpr), round(min(205, g["height"] * 0.69) * dpr)
        rect = (round(center_x * dpr - w / 2), top + round(center_y * dpr - h / 2), w, h)
        capture = (
            nullcontext([])
            if a.no_capture
            else observe(
                self.ui.pid, self.ui.hwnd, rect, profile=getattr(self.ui, "profile", None), max_ms=90000
            )
        )
        paced = a.steps
        # Sweep display phase rather than locking input to the 60 Hz refresh.
        rate = 4.9 if paced else 59

        def focus():
            return gui.GetForegroundWindow() == self.ui.hwnd

        # Playback uses the site's own adaptive quality. Step tests are static.
        if not paced:
            scene.play(self.evaluate, True)
        sleep(0.32)
        script = self.evaluate(viewport.SCRIPT)
        assert script["innerWidth"] == g["innerWidth"] and script["width"] == g["width"]
        with capture as frames:
            sleep(0.22)
            if switch:
                self.output["deactivate"] = viewport.switch_back(
                    self.ui, a.covered, None if self.app else page
                )
            if not a.background and not focus():
                raise RuntimeError("Test run lost focus")
            reads = None
            if trigger:
                if self.app:
                    self.run.focus()
                    self.ui.type(self.w.prompts[0] if self.stream else scene.PROMPT)
                    from controls import stroke

                    stroke(self.ui, bench.wc.VK_RETURN)
                    deadline = now() + 12_000_000_000
                    while not self.snapshot()["started_ns"]:
                        if now() > deadline:
                            raise RuntimeError("The agent failed to start")
                        sleep(0.003)
            mouse.mouse("mousePressed", center_x, center_y)
            if trigger and not self.app:
                reads = self.executor.submit(scene.serial_reads, self.reader.evaluate, self.detailed)
            t0 = now()
            sent = []
            path = []
            i = 0
            x, y = center_x, center_y
            boundary = None
            while True:
                if trigger and boundary is None:
                    if self.app:
                        boundary = self.snapshot()["finished_ns"]
                    elif reads.done():
                        boundary = reads.result()["finished_ns"]
                if trigger and not boundary and now() - t0 > 40 * 1e9:
                    raise RuntimeError("No confirmation from the active workload")
                until = boundary if trigger else t0
                if until and now() - until >= a.seconds * 1e9:
                    break
                i += 1
                x = center_x + round(84 * math.sin(4.3 * i / rate))
                y = center_y + round(32 * math.sin(2.7 * i / rate))
                sent.append(now())
                path.append((sent[-1], x, y))
                mouse.mouse("mouseMoved", x, y)
                due = t0 + round(i / rate * 1e9)
                sleep(max(0.0002, (due - now()) / 1e9))
                i = max(i, int((now() - t0) * rate / 1e9))
            if not sent:
                raise RuntimeError("Agent completed before the first movement")
            mouse.mouse("mouseReleased", x, y)
            drag_end = now()
            sleep(0.19)
            if trigger and self.app:
                native.wait(lambda: self.snapshot()["finished_ns"], 25)
                state = self.snapshot()
                if state.get("phase", state.get("state")) != "complete" or (
                    not self.stream and state["verified"] != 71
                ):
                    raise RuntimeError(state)
                self.output["workload"] = state
                if not self.stream:
                    state["result_bytes"] = self.server.run.result_bytes
            if reads:
                self.output["workload"] = reads.result()
                assert self.output["workload"]["verified"] == 71
        record = self.evaluate("window.__orbitTest.finish()")
        after = page.probe()
        if not a.background and not focus():
            raise RuntimeError("Foreground interrupted during the test")
        camera = scene.camera(self.evaluate)
        if camera == scene.bike.CAMERA or not record["moves"]:
            raise RuntimeError("Expected trusted moves and an actual change to the orbit")
        # Keep dragging through the exact end of the last verified call. No
        # capture setup, page reset or polling pause before the residual sample.
        blocks = [(label, t0, drag_end)]
        if trigger:
            first = max(t0, self.output["workload"]["started_ns"])
            if first >= boundary:
                raise RuntimeError("No active workload during drag")
            blocks = [("work", first, boundary), ("post", boundary, drag_end)]
        for key, start, end in blocks:
            posts = [t for t in sent if start <= t < end]
            info = summarize(record, frames, offset, (start, end), path, paced)
            if key == "post":
                info["first_half_second"] = summarize(
                    record, frames, offset, (start, start + 500 * MS), path, paced
                )
            if not info["delivered"] or (frames and not info["presentation_changes"]):
                raise RuntimeError("No visible rotation: " + str(info))
            self.output["blocks"][key] = dict(
                start_ns=start,
                end_ns=end,
                stats=info,
                offset=offset,
                rect=rect,
                sent=posts,
                frames=[f for f in frames if start <= f["observed_ns"] < end],
            )
            print(
                key,
                info["sent"],
                info["delivered"],
                "RAF",
                info["raf_ms"],
                "visible",
                info["visible_ms"] if paced else info["change_gap_ms"],
                flush=True,
            )
        self.output["blocks"][label].update(before=before, after=after, events=record, path=path)
        if not paced:
            scene.play(self.evaluate, False)
        scene.reset(self.evaluate)

    def verify(self):
        if not self.app:
            return
        tab = self.w.tabs[0]
        chat = native.read(self.run.profile / "chats.json")["sessions"][tab["conversationId"]]
        answer = chat["entries"][-1]["Assistant"]["text"]
        assert answer == (self.w.expected(0) if self.stream else scene.Reader.done)
        if not self.args.plain:
            self.events = metrics.read_trace(self.root / "perf.csv")

    def drive(self):
        if self.args.work == "stream" and not self.app:
            raise ValueError("A standalone browser has no Ternlet agent")
        with ExitStack() as stack:
            self.prepare(stack)
            if self.args.gc:
                from collection import Collections

                collector = Collections(self.page)
            with bench.Load(self.ui, gpu=True) as load:
                self.measure("baseline")
                self.measure("work", trigger=True)
                if not self.args.quick:
                    if self.args.refocus_first:
                        self.measure("refocus", switch=True)
                    if not self.args.steps:
                        scene.play(self.evaluate, True)
                    idle_start = now()
                    sleep(30)
                    self.output["idle"] = (idle_start, now())
                    if not self.args.background and any(
                        not s["foreground"] for s in load if s["at"] >= idle_start
                    ):
                        raise RuntimeError("Foreground interrupted during the idle period")
                    self.measure("elapsed")
                    if not self.args.background and not self.args.refocus_first:
                        self.measure("refocus", switch=True)
                sleep(2)
            if self.args.gc:
                self.output["gc"] = collector.finish(self.output["blocks"])
        self.verify()
        self.output["load"] = load
        for data in self.output["blocks"].values():
            begin, end = data["start_ns"], data["end_ns"]
            data["memory"] = metrics.summarize_memory(load, begin, end)
            if self.events:
                data["host"] = metrics.interval(self.events, begin, end)
        if "idle" in self.output:
            self.output["idle_memory"] = metrics.summarize_memory(load, *self.output["idle"])
        native.write(self.root / "rotation.json", self.output)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("name")
    cli.add_argument("build", help="Prepared build label, or chrome for the standalone control")
    cli.add_argument("--steps", action="store_true", help="Discrete movements with playback paused")
    cli.add_argument("--gc", action="store_true", help="Separate V8 GC trace in the disposable browser")
    cli.add_argument("--work", choices=["tools", "stream", "detail"], default="tools")
    cli.add_argument("--width", type=int, default=900)
    cli.add_argument("--height", type=int, default=743)
    cli.add_argument(
        "--adapter", help="Standalone only. Match the vendor:device pair from observe --adapters"
    )
    cli.add_argument("--seconds", type=int, choices=range(2, 21), default=6)
    for name in (
        "drawer",
        "snap",
        "plain",
        "quick",
        "no-capture",
        "background",
        "refocus-first",
        "covered",
        "native-mouse",
    ):
        cli.add_argument("--" + name, action="store_true")
    args = cli.parse_args()
    if not __debug__ or not args.build.replace("-", "").replace("_", "").isalnum():
        raise ValueError("Use a prepared test build and keep Python assertions enabled")
    Trial(args).drive()
