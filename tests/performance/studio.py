"""Kinetic Studio workload for private copies of Ternlet. No live model needed.

Use start(root / "model", 11 or 71) once per disposable profile. Point Direct
API model "fixture" at server.base_url. With a restored transcript, set its
historyStart to len(entries) to keep the visual history but start a fresh turn.
Open URL and send PROMPT. Poll server.snapshot() in memory. Call shutdown()
and server_close() in a finally block to write the content-free summary.

Balanced runs use autoApproveReadonly and four Allow once clicks on both builds.
Trusted runs use the new session trust UI or the legacy disposable origin grant.
Never mix review automation and automatic edits in the same run.
"""

import json
from pathlib import Path
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "permissions"))
import kinetic  # noqa: E402

URL = kinetic.URL
PROMPT = kinetic.PROMPT
RUNS = kinetic.RUNS
LEGACY_ORIGIN = "https://thomasrohde.github.io"


def plan(count):
    """Preserve the eight original HTTP exchanges and all scene checks."""
    for index, batch in enumerate(kinetic.plan()):
        if count == 71:
            if index == 3:
                batch.extend([("geometry_inspect", {"id": "front-tire"})] * 12)
            if index in (0, 3):
                batch.extend([("geometry_eval", {"geometry": kinetic.bike.TIRE})] * 24)
        if count == 711 and index in (0, 3):
            # Long functional journey only. Keep the four checked writes in
            # their own exchanges and extend both read-only batches with actual
            # geometry work. No deliberate delays or changes to the site.
            batch.extend([("geometry_eval", {"geometry": kinetic.bike.TIRE})] * 350)
        yield batch


class Benchmark(kinetic.StudioServer):
    def __init__(self, output, count):
        self.exchanges = []
        super().__init__(output)
        self.run.steps = plan(count)

    def exchange(self, request):
        # The inherited NativeHandler limits requests to keyless loopback POSTs.
        # Only record counts and the known edit name needed for review. Each
        # run is single-use, with at most eight entries, even on failure.
        received = time.perf_counter_ns()
        with self.lock:
            record, response = self.run.respond(request)
            tools = record["tools"]
            pending = tools[0] if len(tools) == 1 and tools[0] in kinetic.EDITS else None
            self.exchanges.append(
                dict(
                    index=self.run.index,
                    pending=pending,
                    requested=self.run.calls,
                    verified=self.run.verified,
                    revision=self.run.revision,
                    received_ns=received,
                    ready_ns=time.perf_counter_ns(),
                )
            )
            return 200, response

    def snapshot(self):
        """One coherent sample. Times bound fixture work, not frame presentation."""
        with self.lock:
            return dict(
                index=self.run.index,
                state=self.run.state,
                reason=self.run.reason,
                requested=self.run.calls,
                verified=self.run.verified,
                revision=self.run.revision,
                pending=self.exchanges[-1]["pending"] if self.exchanges else None,
                started_ns=self.exchanges[0]["received_ns"] if self.exchanges else None,
                finished_ns=self.exchanges[-1]["ready_ns"] if self.run.state != "running" else None,
                exchanges=[entry.copy() for entry in self.exchanges],
            )

    def server_close(self):
        super().server_close()
        # Never contend with the measured app for disk or poll a replacing file.
        kinetic.write_json(self.output / "summary.json", self.snapshot())

    def enable_legacy_trust(self):
        """v1.22.1 only. It recognized a whole origin, not a path or a session."""
        root = self.output.parent
        profile = root / "Ternlet" / "Profiles" / "Default"
        if (
            root.parent != RUNS
            or self.output.name != "model"
            or self.run.index
            or (root / "instance.json").exists()
            or (root / "mcpbrowser").exists()
            or (profile / "webview-userdata").exists()
        ):
            raise ValueError("Legacy trust requires an unlaunched benchmark profile")

        def read(name):
            path = profile / name
            if path.resolve() != path or not path.is_file() or path.stat().st_nlink != 1:
                raise ValueError("Expected disposable profile files")
            return json.loads(path.read_text(encoding="utf-8-sig"))

        settings, session = read("settings.json"), read("session.json")
        api = settings.get("directApi", {})
        tabs = session.get("tabs", [])
        if (
            settings.get("selectedAgent") != "directApi"
            or settings.get("restoreSession") is not True
            or settings.get("approvedOrigins")
            or settings.get("deniedOrigins")
            or api.get("baseUrl") != self.base_url
            or api.get("model") != "fixture"
            or api.get("apiKey") != ""
            or not tabs
            or session.get("activeIndex") != 0
            or tabs[0].get("url") != URL
            or any(t.get("url") != "ternlet://newtab" for t in tabs[1:])
        ):
            raise ValueError("Use the keyless Studio fixture and a new Studio project")
        settings["approvedOrigins"] = [LEGACY_ORIGIN]
        kinetic.write_json(profile / "settings.json", settings)


def start(output, count=71):
    output = Path(output).resolve()
    if RUNS not in output.parents or count not in (11, 71, 711):
        raise ValueError("Use a new folder under target/permission-runs and 11, 71 or 711 operations")
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        raise ValueError("Use an empty Studio benchmark folder")
    server = Benchmark(output, count)
    try:
        threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.1}, daemon=True).start()
    except Exception:
        server.server_close()
        raise
    return server


def _check_window(ui):
    import win32gui as gui

    ui.verify(ui.hwnd)
    if ui.root.resolve().parent != RUNS or gui.GetClientRect(ui.hwnd) != (0, 0, *ui.xy(1360, 848)):
        raise ValueError("Use a private 1360x848 Ternlet benchmark window")


def trust(ui):
    """Set up session trust before timing. Use the Balanced menu, 460 px dock."""
    _check_window(ui)
    ui.click(*ui.xy(1278, 747))
    time.sleep(0.45)
    ui.click(*ui.xy(1171, 655))
    time.sleep(0.65)


class Approvals:
    """Drive only the four synthetic edit reviews on the foreground Studio tab.

    Keep Studio selected and all menus closed during a balanced run. Poll from
    the existing typing loop. An issued edit predicts a card, not proof it was
    shown. Require four clicks and the fully verified result or fail the run.
    """

    def __init__(self, server, legacy=False):
        self.server = server
        self.point = (960, 232) if legacy else (1025, 320)
        self.clicks = []

    def poll(self, ui):
        state = self.server.snapshot()
        index = state["index"]
        if (
            state["state"] != "running"
            or not state["pending"]
            or self.clicks
            and self.clicks[-1]["index"] == index
        ):
            return False
        # Allow the card to appear. Avoid a blocking click with sleeps and
        # avoid screenshots in the typing loop. Never retry a stale button.
        ready = state["exchanges"][-1]["ready_ns"]
        if time.perf_counter_ns() - ready < 200_000_000:
            return False
        if self.server.output.parent != ui.root.resolve():
            raise ValueError("Studio benchmark window does not own this workload")
        _check_window(ui)
        import win32con as wc

        point = ui.point(*ui.xy(*self.point))
        if self.server.snapshot()["index"] != index:
            return False
        when = time.perf_counter_ns()
        ui.post(wc.WM_MOUSEMOVE, 0, point)
        ui.post(wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, point)
        ui.post(wc.WM_LBUTTONUP, 0, point)
        self.clicks.append(dict(index=index, clicked_ns=when, wait_ns=when - ready))
        return True
