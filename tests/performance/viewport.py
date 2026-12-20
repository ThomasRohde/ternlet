"""A single, newly created test page. Never attach to a personal browser."""

from contextlib import contextmanager
import ctypes
import json
from pathlib import Path
import subprocess
from time import perf_counter_ns as now, sleep
from types import SimpleNamespace
import urllib.request

from websockets.sync.client import connect

from bench import native, gui, wc
import scene

HERE = Path(__file__).resolve().parent
SCRIPT = (HERE / "viewport.js").read_text("utf8")
CHROME = Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
EDGE = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")


class WindowMouse:
    """Replay button drags through a disposable Chromium window's message queue.

    Limit delivery to a single, verified visible child matching the web
    viewport. Never move the desktop pointer or synthesize global input.
    """

    def __init__(self, ui, geometry, top):
        from capture import _validate_target
        import win32process

        _validate_target(ui.pid, ui.hwnd, getattr(ui, "profile", None))
        self.process = win32process
        self.scale = geometry["scale"]
        self.root = ui.hwnd
        width = round(geometry["innerWidth"] * self.scale)
        height = round(geometry["innerHeight"] * self.scale)
        owned = {ui.pid, *(p.pid for p in ui.process.children(recursive=True))}
        choices = []
        observed = []

        def check(hwnd, _):
            if not gui.IsWindowVisible(hwnd):
                return
            pid = win32process.GetWindowThreadProcessId(hwnd)[1]
            if pid not in owned:
                return
            kind = gui.GetClassName(hwnd)
            if not kind.startswith("Chrome_"):
                return
            x, y = gui.ScreenToClient(self.root, gui.ClientToScreen(hwnd, (0, 0)))
            _, _, w, h = gui.GetClientRect(hwnd)
            observed.append((kind, x, y, w, h))
            if (
                kind == "Chrome_RenderWidgetHostHWND"
                and max(abs(x), abs(y - top), abs(w - width), abs(h - height)) <= 6
            ):
                choices.append((hwnd, pid))

        gui.EnumChildWindows(ui.hwnd, check, None)
        if len(choices) != 1:
            raise RuntimeError(f"No unique child for {width}x{height} at y={top}: {observed}")
        self.hwnd, self.pid = choices[0]

    def mouse(self, kind, x, y):
        if self.process.GetWindowThreadProcessId(self.hwnd)[1] != self.pid or not gui.IsChild(
            self.root, self.hwnd
        ):
            raise RuntimeError("The test viewport was replaced during drag")
        x, y = round(x * self.scale), round(y * self.scale)
        msg = {
            "mousePressed": wc.WM_LBUTTONDOWN,
            "mouseMoved": wc.WM_MOUSEMOVE,
            "mouseReleased": wc.WM_LBUTTONUP,
        }[kind]
        gui.PostMessage(self.hwnd, msg, 0 if msg == wc.WM_LBUTTONUP else wc.MK_LBUTTON, x | (y << 16))


class Page:
    """Issue pointer moves without waiting for a round trip on the renderer."""

    def __init__(self, socket):
        self.socket = socket
        self.sequence = 0
        self.pending = {}
        self.ignorable = set()
        self.trace_events = None

    def send(self, method, **params):
        self.sequence += 1
        self.socket.send(json.dumps(dict(id=self.sequence, method=method, params=params)))
        return self.sequence

    def wait(self, seq):
        deadline = now() + 20_000_000_000
        while seq not in self.pending:
            data = json.loads(self.socket.recv(timeout=max(0.01, (deadline - now()) / 1e9)))
            if "id" not in data:
                if self.trace_events:
                    if data.get("method") == "Tracing.dataCollected":
                        self.trace_events(data["params"]["value"])
                    elif data.get("method") == "Tracing.tracingComplete":
                        self.pending["tracingComplete"] = data["params"]
                continue
            if "error" in data:
                raise RuntimeError(data["error"]["message"])
            result = data["result"]
            if "exceptionDetails" in result:
                raise RuntimeError(
                    result["exceptionDetails"].get("exception", {}).get("description", "Page error")
                )
            if data["id"] in self.ignorable:
                self.ignorable.remove(data["id"])
            else:
                self.pending[data["id"]] = result
        return self.pending.pop(seq)

    def call(self, method, **params):
        return self.wait(self.send(method, **params))

    def evaluate(self, expression):
        return self.call(
            "Runtime.evaluate", expression=expression, returnByValue=True, awaitPromise=True
        )["result"].get("value")

    def navigate(self):
        self.call("Page.addScriptToEvaluateOnNewDocument", source=scene.INIT)
        self.call("Page.enable")
        nav = self.call("Page.navigate", url=scene.URL)
        if nav.get("errorText"):
            raise RuntimeError(nav["errorText"])
        sleep(1)
        native.wait(lambda: self.evaluate(scene.READY), 20)
        self.call("Performance.enable")

    def probe(self):
        return {
            r["name"]: r["value"]
            for r in self.call("Performance.getMetrics")["metrics"]
            if r["name"]
            in (
                "JSHeapUsedSize",
                "JSHeapTotalSize",
                "Nodes",
                "TaskDuration",
                "LayoutDuration",
                "ScriptDuration",
                "RecalcStyleDuration",
                "ThreadTime",
            )
        }

    def calibrate(self):
        """Map performance.now() to the midpoint of the shortest round trip."""
        probes = []
        for _ in range(8):
            a = now()
            t = self.evaluate("performance.now()")
            b = now()
            probes.append((b - a, round((a + b) * 0.5 - t * 1e6)))
        width, offset = min(probes)
        return dict(offset_ns=offset, half_round_trip_ms=round(width / 2e6, 4))

    def mouse(self, kind, x, y):
        seq = self.send(
            "Input.dispatchMouseEvent",
            type=kind,
            x=x,
            y=y,
            button="left",
            buttons=0 if kind == "mouseReleased" else 1,
            clickCount=0 if kind == "mouseMoved" else 1,
        )
        if kind == "mouseMoved":
            self.ignorable.add(seq)
        else:
            self.wait(seq)


def chrome_page(ui, landing):
    # The fresh profile, the listening PID and the exact loopback landing
    # page must all agree. Never open a DevTools socket from another profile.
    from capture import _validate_target

    _validate_target(ui.pid, ui.hwnd, ui.profile)
    path = ui.profile / "DevToolsActivePort"
    native.wait(lambda: path.is_file() and path.stat().st_size > 0)
    port = int(path.read_text().splitlines()[0])
    if not any(
        c.status == native.psutil.CONN_LISTEN and c.laddr.ip == "127.0.0.1" and c.laddr.port == port
        for c in ui.process.net_connections("tcp")
    ):
        raise RuntimeError("Not the disposable browser's listener")
    base = f"127.0.0.1:{port}"

    def find():
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(
            "http://" + base + "/json/list", timeout=4
        ) as response:
            rows = [r for r in json.load(response) if r["type"] == "page" and r["url"] in landing]
            return rows[0]["webSocketDebuggerUrl"] if len(rows) == 1 else None

    target = native.wait(find)
    if not target.startswith("ws://" + base + "/devtools/page/"):
        raise ValueError("Unexpected test browser endpoint")
    return connect(target, proxy=None, open_timeout=4, close_timeout=1, max_size=8 * 2**20)


@contextmanager
def chromium(root, landing, exe=CHROME, adapter=None):
    profile = root / "chromium"
    profile.mkdir()
    cmd = [
        str(exe),
        "--user-data-dir=" + str(profile),
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-networking",
        "--disable-sync",
        "--disable-background-mode",
        "--remote-debugging-address=127.0.0.1",
        "--remote-debugging-port=0",
        "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE thomasrohde.github.io",
        "--window-size=900,800",
        "--app=" + landing,
    ]
    if adapter:
        from capture import OBSERVER

        devices = subprocess.check_output([str(OBSERVER), "--adapters"], text=True).splitlines()
        [luid] = [line.split()[1] for line in devices if line.split()[0] == adapter]
        cmd.append("--use-adapter-luid=" + luid)
    proc = subprocess.Popen(
        cmd,
        cwd=root,
        creationflags=subprocess.CREATE_NO_WINDOW,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    ui = SimpleNamespace(
        process=native.psutil.Process(proc.pid), pid=proc.pid, profile=profile, root=root, hwnd=None
    )

    def window():
        handles = []

        def check(hwnd, _):
            if (
                native.wp.GetWindowThreadProcessId(hwnd)[1] == ui.pid
                and gui.IsWindowVisible(hwnd)
                and gui.GetClassName(hwnd).startswith("Chrome_WidgetWin_")
            ):
                handles.append(hwnd)

        gui.EnumWindows(check, None)
        return handles[0] if len(handles) == 1 else None

    try:
        ui.hwnd = native.wait(window)
        with chrome_page(ui, (landing,)) as ws:
            page = Page(ws)
            yield ui, page
    finally:
        if proc.poll() is None:
            if (
                ui.hwnd
                and gui.IsWindow(ui.hwnd)
                and native.wp.GetWindowThreadProcessId(ui.hwnd)[1] == proc.pid
            ):
                gui.PostMessage(ui.hwnd, wc.WM_CLOSE, 0, 0)
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=8)


def resize(ui, page, width, height):
    if not getattr(ui, "profile", None):
        raise ValueError("Only resize standalone Chromium")
    for _ in range(4):
        w, h, dpr = page.evaluate("[innerWidth,innerHeight,devicePixelRatio]")
        if (w, h) == (width, height):
            return
        left, top, right, bottom = gui.GetWindowRect(ui.hwnd)
        gui.SetWindowPos(
            ui.hwnd,
            0,
            0,
            0,
            right - left + round((width - w) * dpr),
            bottom - top + round((height - h) * dpr),
            wc.SWP_NOACTIVATE | wc.SWP_NOZORDER,
        )
        sleep(0.45)
    raise RuntimeError(f"Unable to match viewport {w}x{h} to {width}x{height}")


def activate(ui):
    from capture import _validate_target

    _validate_target(ui.pid, ui.hwnd, getattr(ui, "profile", None))
    if gui.GetForegroundWindow() != ui.hwnd:
        ctypes.windll.user32.SetForegroundWindow(ui.hwnd)
        if gui.GetForegroundWindow() != ui.hwnd:
            from win32com.client import Dispatch

            Dispatch("WScript.Shell").AppActivate(ui.pid)
    native.wait(lambda: gui.GetForegroundWindow() == ui.hwnd, 2)


def switch_back(ui, covered=False, standalone=None):
    """Test loss of focus alone or complete coverage by another test window."""
    if gui.GetForegroundWindow() != ui.hwnd:
        raise RuntimeError("The test window lost focus before the switch")
    if standalone:
        # Windows can refuse activation of an unrelated process while Chrome
        # owns the foreground. Open only a blank window in the test profile.
        size = dict(left=8, top=8, width=260, height=120)
        if covered:
            scale = standalone.evaluate("devicePixelRatio")
            x, y, right, bottom = gui.GetWindowRect(ui.hwnd)
            size = dict(
                left=round(x / scale),
                top=round(y / scale),
                width=round((right - x) / scale),
                height=round((bottom - y) / scale),
            )
        target = standalone.call("Target.createTarget", url="about:blank", newWindow=True, **size)
        try:

            def other_window():
                hwnd = gui.GetForegroundWindow()
                return hwnd and hwnd != ui.hwnd and native.wp.GetWindowThreadProcessId(hwnd)[1] == ui.pid

            native.wait(other_window, 2)
            start = now()
            sleep(5 if covered else 0.6)
            if not other_window():
                raise RuntimeError("Unexpected change of foreground window")
        finally:
            standalone.call("Target.closeTarget", targetId=target["targetId"])
        native.wait(lambda: gui.GetForegroundWindow() == ui.hwnd, 2)
        return start, now()
    bounds = (12, 12, 240, 100)
    if covered:
        left, top, right, bottom = gui.GetWindowRect(ui.hwnd)
        bounds = (left, top, right - left, bottom - top)
    alt = gui.CreateWindow(
        "STATIC", "Ternlet focus test", wc.WS_OVERLAPPEDWINDOW, *bounds, 0, 0, 0, None
    )
    try:
        gui.ShowWindow(alt, wc.SW_SHOWNORMAL)
        ctypes.windll.user32.SetForegroundWindow(alt)
        gui.PumpWaitingMessages()
        if gui.GetForegroundWindow() == ui.hwnd:
            # Same activation fallback as for the main window, restricted
            # to the window just created by this test process.
            from win32com.client import Dispatch

            Dispatch("WScript.Shell").AppActivate(native.wp.GetWindowThreadProcessId(alt)[1])
            gui.PumpWaitingMessages()
        native.wait(lambda: gui.GetForegroundWindow() == alt, 2)
        start = now()
        for _ in range(100 if covered else 12):
            gui.PumpWaitingMessages()
            sleep(0.05)
        if gui.GetForegroundWindow() != alt:
            raise RuntimeError("Unexpected change of foreground window")
        activate(ui)
        return (start, now())
    finally:
        gui.DestroyWindow(alt)
