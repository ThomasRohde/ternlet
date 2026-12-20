"""Serial native benchmark for Ternlet. See README.md. Only uses private test HWNDs."""

import argparse
from contextlib import ExitStack, contextmanager
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
from sampler import Load
import time
from time import perf_counter_ns as now
import uuid

import metrics
import studio
import workloads
from native import Desktop, native, wc, gui

native.OUT = studio.RUNS
ROOT = native.REPO
RELEASES = {
    "v1.22.1": "21b3719488ff1061e563d1547f0d6ee8bcdff3588a5fad56d0b2d72bddb88f0c",
    "v1.23.0": "c430839741214e1e6019dbffbd842b1d738141fe673154a70ae1d0a6176efd14",
}
MODES = {
    "idle": ["idle"],
    "read": ["read"],
    "settle": ["read"],
    "edit": ["edit"],
    "stream": ["stream"],
    "background": ["stream", "idle"],
    "two": ["stream", "read"],
    "reading": ["stream", "idle"],
    "reading-input": ["stream"],
    "inspect": ["read"],
    "three": ["stream", "stream", "read"],
    "controls": ["stream", "idle", "idle"],
    "stop": ["hold"],
    "review": ["review"],
    "browser": ["idle", "idle"],
}
BICYCLE = ("studio", "balanced", "bike", "studio-controls")
MIB = 1024**2
W, H = 1360, 848
HEIGHT = 300


def history(n):
    """Build durable receipts only. Live calls below supply actual JSON payloads."""
    if n == 0:
        return []
    if n < 3:
        raise ValueError("Use zero or at least three history entries")
    tool_names = (
        "geometry_eval",
        "scene_inspect",
        "scene_apply",
        "geometry_inspect",
        "scene_capture",
        "scene_validate",
    )
    rows = []
    sizes = [81, 33, 38] if n == 152 else [n]
    if n > 152:
        groups = n // 50
        sizes = [50] * (groups - 1) + [n - (groups - 1) * 50]
    for i, size in enumerate(sizes):
        length = (4570, 1944, 1841)[i % 3]
        rows.append(dict(User=dict(id=len(rows) + 1, text="Refine this bicycle in the test project.")))
        for j in range(size - 2):
            tool = tool_names[j % len(tool_names)]
            rows.append(
                dict(ToolCall=dict(id=len(rows) + 1, title=tool, raw_tool_name=tool, status="Completed"))
            )
        text = (
            "### Geometry and finishes\n\n- **Wheels** with a detailed rim and precise spokes.\n"
            "- Refined frame, cockpit and suspension for the racing bicycle.\n"
            "- Verified the latest revision and checked the camera.\n\n"
            "See the [reference](https://example.invalid/).\n\n"
        ) * 22
        rows.append(
            dict(
                Assistant=dict(
                    id=len(rows) + 1,
                    text=text[:length],
                    prompt_text="Refine this bicycle in the test project.",
                    created_at="12:45",
                    agent_name="Fixture",
                )
            )
        )
    assert len(rows) == n
    return rows


@contextmanager
def launch(name, exe, trace, website, debug_page=False):
    folder = native.folder(name)
    binary = folder / "ternlet.exe"
    shutil.copy2(exe, binary)
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("WEBVIEW2_", "TERNLET_")) and not k.endswith("_API_KEY")
    }
    domain = ", EXCLUDE thomasrohde.github.io" if website else ""
    env.update(
        LOCALAPPDATA=str(folder),
        APPDATA=str(folder),
        RUST_LOG="warn",
        TERNLET_PERF="1" if trace else "0",
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=(
            '--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1'
            + domain
            + '"'
            + (" --remote-debugging-port=0" if debug_page else "")
        ),
    )
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = wc.SW_SHOWNOACTIVATE
    ui = None
    with (folder / "app.log").open("wb") as log:
        proc = subprocess.Popen(
            [str(binary)],
            cwd=folder,
            env=env,
            stdout=log,
            stderr=log,
            creationflags=subprocess.CREATE_NO_WINDOW,
            startupinfo=startup,
        )
    try:
        native.write(
            folder / "instance.json",
            dict(pid=proc.pid, started=native.psutil.Process(proc.pid).create_time()),
        )
        ui = Desktop(name)
        ui.verify(ui.hwnd)
        left, top, right, bottom = gui.GetWindowRect(ui.hwnd)
        _, _, w, h = gui.GetClientRect(ui.hwnd)
        dw, dh = ui.xy(W, H)
        gui.SetWindowPos(
            ui.hwnd,
            wc.HWND_BOTTOM,
            0,
            0,
            dw + right - left - w,
            dh + bottom - top - h,
            wc.SWP_NOACTIVATE | wc.SWP_SHOWWINDOW,
        )
        time.sleep(0.6)
        assert gui.GetClientRect(ui.hwnd) == (0, 0, dw, dh), "Unexpected client size"
        yield ui
    except BaseException:
        if ui and proc.poll() is None:
            ui.snap("failure")
        raise
    finally:
        if proc.poll() is None:
            if ui:
                ui.post(wc.WM_CLOSE)
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.terminate()  # The private Popen handle, never a process name.
                proc.wait(timeout=10)
        if proc.returncode:
            raise RuntimeError(f"Test copy exited with {proc.returncode}")
        binary.unlink()


class Run:
    def __init__(self, args, folder):
        self.args = args
        self.folder = folder
        self.profile = native.profile(folder)
        self.windows = {}
        self.strokes = []
        self.is_studio = args.case in BICYCLE
        self.legacy = args.version == "v1.22.1"
        self.drawer = False
        self.drafts = {}
        self.selected = 0
        self.server = self.reviews = self.fixture = None

    def prepare(self, stack):
        args = self.args
        settings = dict(
            restoreSession=True,
            edgeImportDismissed=True,
            darkMode=False,
            autoUpdate=dict(autoCheck=False, autoDownload=False),
            showBookmarksBar=False,
            agentAttentionSound=False,
            agentAttentionTaskbar=False,
            autoApproveReadonly=True,
            dock=dict(width=460, drawerHeight=HEIGHT),
            permissions=dict(mode="balanced"),
        )
        if self.is_studio:
            calls = {"bike": 11, "studio-controls": 711}.get(args.case, 71)
            self.server = s = studio.start(self.folder / "model", calls)
            stack.callback(s.server_close)
            stack.callback(s.shutdown)
            settings.update(
                selectedAgent="directApi", directApi=dict(baseUrl=s.base_url, model="fixture", apiKey="")
            )
            cid = str(uuid.uuid4())
            self.tabs = [dict(conversationId=cid, url=studio.URL, title="Kinetic Studio")]
            if args.case == "studio-controls":
                self.tabs.append(
                    dict(conversationId=str(uuid.uuid4()), url="ternlet://newtab", title="New Tab")
                )
            sessions = {cid: dict(agent="directApi", directModel="fixture")}
            if args.case == "balanced":
                self.reviews = studio.Approvals(s, legacy=self.legacy)
        else:
            self.fixture = w = stack.enter_context(
                workloads.start(
                    self.folder,
                    MODES[args.case],
                    count=args.calls,
                    seconds=args.seconds,
                    parts=args.parts,
                )
            )
            self.tabs, sessions = w.tabs, w.sessions
            settings.update(w.settings)
            if args.case == "edit" and self.legacy:
                settings["approvedOrigins"] = [w.tabs[0]["url"].rstrip("/")]
        for i, chat in enumerate(sessions.values()):
            rows = history(args.entries if i == 0 or args.case == "background" else 0)
            if args.case == "reading" and i == 1:
                # Large source, tiny rendered document. It must remain inline.
                rows = history(3)
                rows[-1]["Assistant"]["text"] = "Everything fits.\n\n" + "".join(
                    f"[reference{i}]: https://example.invalid/part-{i}\n" for i in range(500)
                )
            chat.update(entries=rows, historyStart=len(rows))
        self.profile.mkdir(parents=True, exist_ok=False)
        native.write(self.profile / "settings.json", settings)
        native.write(self.profile / "session.json", dict(activeIndex=0, tabs=self.tabs))
        native.write(self.profile / "chats.json", dict(history=[], sessions=sessions))
        if self.is_studio and self.legacy and not self.reviews:
            self.server.enable_legacy_trust()

    def click(self, x, y):
        self.ui.click(*self.ui.xy(x, y))

    def tab(self, i):
        if i != self.selected:
            self.click(100 + 216 * i, 16)
            native.wait(lambda: native.read(self.profile / "session.json")["activeIndex"] == i, 5)
            self.selected = i

    def focus(self):
        self.click(1080, 688 - (HEIGHT - 36 if self.drawer else 0))

    def resume_typing(self):
        from controls import stroke

        self.focus()
        # A soft-wrapped draft can have several visual lines. End alone
        # would insert the next batch in the middle of the draft.
        for _ in range(2 + len(self.drafts.get(self.selected, "")) // 25):
            stroke(self.ui, wc.VK_DOWN)
        stroke(self.ui, wc.VK_END)

    def toggle(self):
        self.click(960, 799 - (HEIGHT - 36 if self.drawer else 0))
        self.drawer = not self.drawer
        time.sleep(0.28)

    def prompt(self, i, text):
        self.tab(i)
        self.focus()
        self.ui.type(text)
        # Return without a fixed pause. A fast active case can finish while
        # ordinary UI automation is still waiting for its Enter key.
        from controls import stroke

        stroke(self.ui, wc.VK_RETURN)

    def snapshot(self):
        if self.server:
            s = self.server.snapshot()
            return dict(s, phase=s["state"])
        states = [self.fixture.state(i) for i, m in enumerate(MODES[self.args.case]) if m != "idle"]
        phases = [s["phase"] for s in states]
        return dict(
            started_ns=min((s["started_ns"] for s in states if s["started_ns"]), default=None),
            finished_ns=max((s["finished_ns"] for s in states if s["finished_ns"]), default=None),
            phase="failed"
            if "failed" in phases
            else "complete"
            if all(p == "complete" for p in phases)
            else "running",
            verified=sum(s["verified"] for s in states),
            agents=states,
        )

    def type_for(self, label, n, active=False):
        begin = now()
        due = begin
        chars = "A quick red bicycle turns right past twelve trees. 0123456789 "
        count = 0
        while count < n:
            if self.reviews and active and self.reviews.poll(self.ui):
                # Allow focuses the button. Put the caret back without changing the saved draft.
                self.resume_typing()
            if active and self.snapshot()["phase"] != "running":
                break
            self.ui.verify(self.ui.hwnd)
            when = now()
            if when - begin > 90 * 10**9:
                raise RuntimeError("Typing interval exceeded the fixture limit")
            key = chars[count % len(chars)]
            gui.PostMessage(self.ui.hwnd, wc.WM_CHAR, ord(key), 1)
            self.strokes.append(when)
            self.drafts[self.selected] = self.drafts.get(self.selected, "") + key
            count += 1
            due = max(due + self.args.period * metrics.MS, now())
            time.sleep(max(0.001, (due - now()) / 1e9))
        if active:
            state = self.snapshot()
            self.windows[label] = (state["started_ns"], state["finished_ns"] or now())
        else:
            self.windows[label] = (begin, now())
        time.sleep(0.45)

    def glyphs(self):
        """Corroboration only. Observe the first text line, excluding borders,
        buttons and adjacent agent activity. Never poll PrintWindow for timing."""
        from capture import observe
        from viewport import activate
        from controls import stroke

        if self.args.case not in ("idle", "studio", "read", "stream"):
            raise ValueError("Choose one foreground composer")
        activate(self.ui)
        self.focus()
        active = self.args.case != "idle"
        if active:
            self.ui.type(studio.PROMPT if self.server else self.fixture.prompts[0])
        x, y = self.ui.xy(930, 678 - (HEIGHT - 36 if self.drawer else 0))
        roi = (x, y, *self.ui.xy(367, 18))
        with observe(self.ui.pid, self.ui.hwnd, roi) as frames:
            time.sleep(0.3)
            if active:
                stroke(self.ui, wc.VK_RETURN)
                self.wait_started()
                time.sleep(0.075)
            for c in "MWMWWMWMWMMWMMWWMWMWMWMW":
                if active and self.snapshot()["phase"] != "running":
                    break
                self.ui.verify(self.ui.hwnd)
                if gui.GetForegroundWindow() != self.ui.hwnd:
                    raise RuntimeError("Focus changed")
                self.strokes.append(now())
                gui.PostMessage(self.ui.hwnd, wc.WM_CHAR, ord(c), 1)
                self.drafts[0] = self.drafts.get(0, "") + c
                time.sleep(0.125)
            end = now()
            time.sleep(0.22)
        if not self.strokes:
            raise ValueError("No glyphs dispatched")
        self.windows["glyphs"] = (self.strokes[0], end)
        if active:
            native.wait(lambda: self.snapshot()["phase"] != "running", 40)
            state = self.snapshot()
            assert state["phase"] == "complete", state
            self.windows["active"] = (state["started_ns"], state["finished_ns"])
        self.observation = dict(frames=frames, roi=roi, end=end)

    def wait_started(self):
        deadline = now() + 12 * 10**9
        while self.snapshot()["started_ns"] is None:
            if now() > deadline:
                raise RuntimeError("Test agent did not start")
            time.sleep(0.003)

    def drive(self, ui):
        self.ui = ui
        args = self.args
        if self.server:
            time.sleep(3.8)
        else:
            native.wait(lambda: all(self.fixture.state(i)["ready"] for i in range(len(self.tabs))), 18)
            time.sleep(0.85)
        if args.snap:
            ui.snap("ready")
        if (self.is_studio and not self.reviews or args.case == "edit") and not self.legacy:
            studio.trust(ui)
        if args.case == "settle":
            from viewport import activate

            activate(ui)
        if args.drawer:
            self.toggle()
        if args.snap:
            ui.snap("configured")
        start = now()
        time.sleep(args.idle)
        self.windows["idle"] = (start, now())
        if args.glyphs:
            self.glyphs()
        elif args.case == "idle":
            self.focus()
            self.type_for("typing", args.keys)
        elif args.case in (
            "controls",
            "stop",
            "browser",
            "review",
            "studio-controls",
            "reading",
            "settle",
        ):
            import controls

            controls.exercise(self)
        else:
            if self.server:
                self.prompt(0, studio.PROMPT)
            else:
                for i, mode in enumerate(MODES[args.case]):
                    self.tab(i)
                    if mode != "idle":
                        self.prompt(i, self.fixture.prompts[i])
            self.wait_started()
            if args.case == "background":
                self.focus()
            if args.case == "reading-input":
                # Exercise a growing Markdown reply with the viewport held
                # over an earlier passage. Tail-only tests miss this work.
                native.wait(lambda: self.fixture.state(0)["verified"] >= 1550, 22)
                for _ in range(7):
                    ui.command("wheel 1090 401 3")
                time.sleep(0.25)
                if args.snap:
                    ui.snap("reading")
                self.focus()
                reading = now()
            # Enter leaves the composer focused. Do not spend most of a fast
            # model's first batch waiting for a click before starting to type.
            self.type_for("active", 4000, True)
            state = self.snapshot()
            if state["phase"] != "complete":
                raise RuntimeError(f"Unexpected workload outcome: {state}")
            if args.case == "reading-input":
                if not self.strokes or reading >= state["finished_ns"]:
                    raise ValueError("No edits during the scrolled-back stream")
                self.windows["reading"] = (reading, state["finished_ns"])
                if args.snap:
                    ui.snap("finished")
                    if args.version == "candidate":
                        from controls import passage_change

                        if passage_change(self, "reading", "finished", bottom=400) >= 1:
                            raise ValueError("Typing or streaming moved the reading anchor")
            if self.reviews:
                assert len(self.reviews.clicks) == 4, self.reviews.clicks
            if self.server:
                assert state["revision"] == 4 and state["verified"] == state["requested"]
            time.sleep(0.85)
            if args.keys:
                self.type_for("after", args.keys)
            if args.case == "inspect":
                # The last result is below the tool list. It must still be
                # available after finishing a run with the inspector open.
                ui.snap("top")
                for i in range(1, 18):
                    ui.command("wheel 1327 694 -3")
                    if i in (5, 9, 13, 17):
                        ui.snap(f"result-{i}")
            if args.compare_drawer:
                self.toggle()
                self.resume_typing()
                time.sleep(0.25)
                self.type_for("opposite", args.keys)
        time.sleep(0.7)
        if args.snap:
            ui.snap("complete")
        # Give the debounced writer and the profiler drain time before shutdown.
        time.sleep(1.35)

    def check(self):
        saved = native.read(self.profile / "chats.json")["sessions"]
        counts = []
        for i, tab in enumerate(self.tabs):
            s = saved.get(tab["conversationId"], {})
            entries = s.get("entries", [])
            actual = s.get("draft", "")
            expected = self.drafts.get(i, "")
            if actual != expected:
                raise ValueError(
                    f"Tab {i}: expected {len(expected)} draft characters, got {len(actual)}; "
                    f"first difference {next((j for j, (a, b) in enumerate(zip(actual, expected)) if a != b), None)}"
                )
            if self.server and i == 0 or self.fixture and MODES[self.args.case][i] != "idle":
                answer = studio.kinetic.DONE if self.server else self.fixture.expected(i)
                assert not any(s.get(k) for k in ("interrupted", "failed", "cancelled")), (
                    "Unfinished turn"
                )
                text = entries[-1].get("Assistant", {}).get("text", "") if entries else ""
                if text != answer:
                    raise ValueError(
                        f"Tab {i}: expected {len(answer)} response characters, got {len(text)}"
                    )
            counts.append(len(entries))
        return counts


def benchmark(args):
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    if args.case == "reading-input" and args.seconds < 24:
        raise ValueError("Use --seconds 32 for the reading-input test")
    binary = args.exe.resolve(strict=True)
    digest = hashlib.sha256(binary.read_bytes()).hexdigest()
    if args.public and digest != RELEASES.get(args.version):
        raise ValueError("Unknown or mismatched public binary")
    if args.version == "v1.22.1" and not args.public:
        source = native.read(binary.parent / "source.json")
        if source["revision"] != "c6aa4ee5df65033b9808a626750b1634639b0795":
            raise ValueError("Legacy mode only supports the verified 1.22.1 source")
    folder = native.folder(args.name)
    if folder.exists():
        raise ValueError("Use a fresh benchmark directory")
    folder.mkdir(parents=True)
    run = Run(args, folder)
    with ExitStack() as stack:
        run.prepare(stack)
        with launch(
            args.name,
            binary,
            not args.public and not args.no_trace,
            run.is_studio,
            args.case in ("browser", "controls"),
        ) as ui:
            info = ui.info()
            with Load(ui) as load:
                run.drive(ui)
            if args.case == "settle":
                for label, (start, end) in run.windows.items():
                    if label == "idle":
                        continue
                    samples = [s for s in load if start <= s["at"] < end]
                    if not samples or not all(s["foreground"] for s in samples):
                        raise RuntimeError(f"Unverified foreground during {label}")
        state = run.snapshot()
        counts = run.check()
        if run.reviews:
            state["approval_count"] = len(run.reviews.clicks)
        verification = dict(
            entries=counts, exact_draft=True, draft_chars=sum(map(len, run.drafts.values()))
        )
        config = {
            **vars(args),
            "exe": binary.name,
            "sha256": digest,
            "dpi": info["dpi"],
            "client": info["client"],
        }
        output = dict(
            config=config,
            load=load,
            windows=run.windows,
            verification=verification,
            workload=state,
            posts=run.strokes,
        )
        if args.glyphs:
            output["observation"] = run.observation
        if args.case in ("stream", "background", "controls", "reading", "reading-input"):
            output["deltas"] = run.fixture.runs[0].sent_ns
        native.write(folder / "run.json", output)
        analyze(folder, output)


def analyze(folder, output):
    trace = folder / "perf.csv"
    events = metrics.read_trace(trace) if trace.is_file() else {}
    if not events and not (output["config"]["public"] or output["config"]["no_trace"]):
        raise RuntimeError("Expected a profiler-enabled executable")
    pairs = metrics.match(events, output["posts"]) if events else []
    output["intervals"] = {}
    agents = output["workload"].get("agents", [])
    if len(agents) > 1:
        start = max(agent["started_ns"] for agent in agents)
        end = min(agent["finished_ns"] for agent in agents)
        if start >= end or not any(start <= t < end for t in output["posts"]):
            raise RuntimeError("No edit while all agents were working")
        output["windows"]["concurrent"] = (start, end)
    for label, (start, end) in output["windows"].items():
        data = metrics.interval(events, start, end, pairs)
        if label == "active" and "deltas" in output and events.get("delta"):
            received = [event[0] for event in events["delta"]]
            sent = output["deltas"]
            if len(sent) != len(received) or any(t < s for t, s in zip(received, sent)):
                raise ValueError("Missing or reordered ACP event markers")
            delivery = [round((t - s) / metrics.MS, 4) for t, s in zip(received, sent)]
            data["samples"]["acp_to_ui"] = delivery
            data["metrics"]["acp_to_ui"] = metrics.distribution(delivery)
        if label == "glyphs":
            observation = output["observation"]
            visible = metrics.visible_changes(
                observation["frames"], output["posts"], observation["end"], 32
            )
            data["samples"]["visible"] = visible["values"]
            data["metrics"]["visible"] = metrics.distribution(visible["values"])
            data["counts"].update(missing=visible["missing"], noisy=visible["noisy"])
            print(
                "Composed glyphs",
                data["metrics"]["visible"],
                "missing",
                visible["missing"],
                "noisy",
                visible["noisy"],
            )
        data["memory"] = metrics.summarize_memory(output["load"], start, end)
        data["foreground_samples"] = sum(
            1 for s in output["load"] if start <= s["at"] < end and s["foreground"]
        )
        output["intervals"][label] = data
        print(
            label,
            data["seconds"],
            "seconds",
            data["metrics"].get("total", {}),
            "frames",
            data["counts"].get("frame", 0),
            "RAM",
            data["memory"].get("available_min"),
            flush=True,
        )
    print("Validated", output["verification"], "verified", output["workload"]["verified"], flush=True)
    native.write(folder / "result.json", output)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("name")
    cli.add_argument("exe", type=Path)
    cli.add_argument("case", choices=list(MODES) + list(BICYCLE))
    cli.add_argument("--version", choices=list(RELEASES) + ["candidate"], default="candidate")
    cli.add_argument("--public", action="store_true")
    cli.add_argument("--no-trace", action="store_true")
    cli.add_argument("--snap", action="store_true")
    cli.add_argument(
        "--glyphs", action="store_true", help="Separate focus and composition check with sparse WGC"
    )
    cli.add_argument(
        "--paste", action="store_true", help="Opt into clipboard-preserving focused paste test"
    )
    cli.add_argument("--drawer", action="store_true")
    cli.add_argument("--compare-drawer", action="store_true")
    cli.add_argument("--entries", type=int, default=0)
    cli.add_argument("--keys", type=int, default=120)
    cli.add_argument("--period", type=int, default=36, help="Typing interval in ms")
    cli.add_argument("--calls", type=int, default=100)
    cli.add_argument("--parts", type=int, default=64)
    cli.add_argument("--seconds", type=float, default=12)
    cli.add_argument("--idle", type=float, default=2)
    cli.add_argument("--hold", type=float, default=5, help="Seconds to observe the silent Stop fixture")
    benchmark(cli.parse_args())
