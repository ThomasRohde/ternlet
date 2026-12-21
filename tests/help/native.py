"""Offline Ternlet Help acceptance test on an isolated Windows WebView2 profile.

Reuses the repository's PID-verified window and page fixtures. Does not read
the clipboard, type into other programs or connect to a real provider.
"""
import argparse
import ctypes
import json
from pathlib import Path
import subprocess
import sys
import time
import uuid

import win32con as wc
import win32gui as gui

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "parallel"))
import windows as native

native.OUT = native.REPO / "reports" / "help"
ORIGIN = "https://help.ternlet.invalid/"
ALIAS = "ternlet://help"


class Handbook(native.Window):
    @classmethod
    def launch(cls, name, build):
        try:
            native.start(name, build)
        except RuntimeError as err:
            # Compiling another copy of the UI at the same time can delay
            # Direct3D initialization. Reattach to the same verified PID.
            if "Timed out waiting" not in str(err) or "Window.find" not in str(err):
                raise
        return cls(name)

    def size(self, width, height):
        self.verify(self.hwnd)
        scale = ctypes.windll.user32.GetDpiForWindow(self.hwnd) / 96
        l, t, r, b = gui.GetWindowRect(self.hwnd)
        _, _, w, h = gui.GetClientRect(self.hwnd)
        gui.SetWindowPos(self.hwnd, wc.HWND_BOTTOM, 30, 30, round(width * scale)+r-l-w,
                         round(height * scale)+b-t-h, wc.SWP_SHOWWINDOW | wc.SWP_NOACTIVATE)
        time.sleep(.65)

    def shot(self, name):
        self._print_window(self.root / (name + ".png"))
        print(self.root / (name + ".png"), flush=True)

    def point_click(self, x, y):
        scale = ctypes.windll.user32.GetDpiForWindow(self.hwnd) / 96
        self.click(round(x * scale), round(y * scale))

    def ready(self, name, selector="h1"):
        address = native.CANVAS if name == native.CANVAS else ORIGIN + name

        def loaded():
            try:
                with self._fixture_page(address) as ws:
                    return Client(ws).eval("!!document.querySelector(" + json.dumps(selector) + ")")
            except (ValueError, StopIteration, FileNotFoundError, ConnectionError):
                return False
        native.wait(loaded, 30)
        time.sleep(.35)


class Client:
    def __init__(self, socket):
        self.ws = socket
        self.seq = 0

    def send(self, method, **params):
        self.seq += 1
        self.ws.send(json.dumps(dict(id=self.seq, method=method, params=params)))
        while True:
            data = json.loads(self.ws.recv(timeout=10))
            if data.get("id") != self.seq:
                continue
            if "error" in data or "exceptionDetails" in data.get("result", {}):
                raise RuntimeError(data)
            return data["result"]

    def eval(self, expr):
        return self.send("Runtime.evaluate", expression=expr, returnByValue=True)["result"].get("value")

    def click(self, selector):
        xy = self.eval("(()=>{const n=document.querySelector("+json.dumps(selector)+");"
                       "n.scrollIntoView({block:'nearest'});const r=n.getBoundingClientRect();"
                       "return [r.x+r.width/2,r.y+r.height/2]})()")
        for kind in ("mousePressed", "mouseReleased"):
            self.send("Input.dispatchMouseEvent", type=kind, x=xy[0], y=xy[1], button="left", clickCount=1)
        time.sleep(.2)

    def input(self, text):
        self.send("Input.insertText", text=text)

    def key(self, key, code):
        for kind in ("keyDown", "keyUp"):
            self.send("Input.dispatchKeyEvent", type=kind, key=key, windowsVirtualKeyCode=code)
        time.sleep(.15)

    def question(self, text):
        self.click("#question")
        self.eval("document.querySelector('#question').select()")
        self.input(text)
        self.click("#ask button[type=submit]")

    def wait(self, expression):
        native.wait(lambda: self.eval(expression), 20)


def journey(w, fixture, args):
    w.size(args.width, args.height)
    print(w.info(), flush=True)
    time.sleep(2)
    w.ready("", ".hero")
    w.shot("home")
    assert not native.request(fixture)["started"]
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        assert not p.eval("!!window.__TERNLET_INITIAL_CONFIG__")
        assert p.eval("document.documentElement.scrollWidth <= innerWidth")
        p.click("#query")
        p.input("permissons")
        p.wait("!!document.querySelector('#results a')")
        assert p.eval("document.querySelector('#results a').pathname==='/agents/permissions'")
        w.shot("search")
        p.click("#ask-open")
        p.wait("document.querySelector('#ask button[type=submit]').disabled === false")
        assert not native.request(fixture)["started"]
        p.question("How do I review permissions?")
        p.wait("!!document.querySelector('#answer a')")
        w.shot("ask")
        stats = native.request(fixture)
        assert stats["searched"] == stats["read"] == 1 and not stats["rejected"], stats
        p.question("fixture fail")
        native.wait(lambda: native.request(fixture)["failed"] > 0)
        p.wait("document.querySelector('.stop').hidden")
        assert p.eval("!!document.querySelector('#answer').textContent && !document.querySelector('#answer a')")
        w.shot("provider-error")
        p.question("fixture wait")
        native.wait(lambda: native.request(fixture)["waiting"] == 1)
        w.shot("waiting")
        p.click(".stop")
        native.wait(lambda: native.request(fixture)["closed"] == 1)
        p.question("How do I connect Codex?")
        p.wait("!!document.querySelector('#answer a')")
        assert native.request(fixture)["read"] == 2
        p.click("#ask .dismiss")
        p.click(".popular a:last-child")
    w.ready("shortcuts", "article")
    w.shot("shortcuts")
    with w._fixture_page(ORIGIN + "shortcuts") as ws:
        p = Client(ws)
        assert p.eval("document.querySelector('article').textContent.includes('Ctrl+T')")
        p.eval("history.back()")
    w.ready("")
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        p.eval("history.forward()")
    w.ready("shortcuts")
    w.size(830, 650)
    w.shot("narrow")
    with w._fixture_page(ORIGIN + "shortcuts") as ws:
        p = Client(ws)
        assert p.eval("document.documentElement.scrollWidth <= innerWidth")
    w.size(args.width, args.height)
    print("Verified search, privacy, provider tools, error, Stop, retry and Back/Forward.",flush=True)
    with w._fixture_page(ORIGIN + "shortcuts") as ws:
        p = Client(ws)
        p.click(".brand")
    w.ready("")
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        p.click("a[href='/canvas/first-canvas']")
    w.ready("canvas/first-canvas","button.action")
    with w._fixture_page(ORIGIN + "canvas/first-canvas") as ws:
        p = Client(ws)
        p.wait("document.querySelector('article .shot img')?.naturalWidth > 0")
        p.click("button.action")
    session = native.profile(w.root) / "session.json"
    native.wait(lambda: any(t["url"]==native.CANVAS for t in native.read(session)["tabs"]))
    time.sleep(2)
    w.shot("canvas")
    with w._fixture_page(native.CANVAS) as ws:
        p = Client(ws)
        p.wait("!!document.querySelector('.home-handbook')")
        p.click(".home-handbook")
    w.ready("canvas","article")
    w.shot("canvas-guide")
    assert native.read(session)["tabs"][-1]["url"] == ALIAS + "/canvas"
    with w._fixture_page(ORIGIN + "canvas") as ws:
        p = Client(ws)
        p.click(".library a[href='/canvas/first-canvas']")
    # A second tab already has that guide. Check the alias via the session.
    native.wait(lambda: native.read(session)["tabs"][-1]["url"] == ALIAS + "/canvas/first-canvas")
    assert not native.request(fixture)["rejected"]
    print("Verified Help → built-in Canvas → Help and persisted guide URL.",flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", choices=["debug","release"], default="debug")
    parser.add_argument("--dark", action="store_true")
    parser.add_argument("--width", type=int, default=1520)
    parser.add_argument("--height", type=int, default=950)
    args = parser.parse_args()
    name = "test-" + uuid.uuid4().hex[:8]
    root = native.folder(name)
    root.mkdir(exist_ok=False, parents=True)
    print(root, flush=True)
    with (root / "fixture.log").open("wb") as stream:
        process = subprocess.Popen(["node", str(HERE / "ask-provider.mjs"), str(root), "--profile"],
            stdout=stream, stderr=stream, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            native.wait((root / "ready.json").is_file)
            ready = native.read(root / "ready.json")
            native.write(root / "fixture.json", dict(ready, sites=[ORIGIN]))
            settings = native.profile(root) / "settings.json"
            native.write(settings, dict(native.read(settings), darkMode=args.dark,showBookmarksBar=False))
            w = Handbook.launch(name, args.build)
            try:
                journey(w, ready["control"], args)
            finally:
                w.close()
            w = Handbook.launch(name, args.build)
            try:
                w.size(args.width,args.height)
                time.sleep(2)
                state = native.read(native.profile(root) / "session.json")
                assert state["tabs"][state["activeIndex"]]["url"] == ALIAS + "/canvas/first-canvas", state
                w.shot("restored")
                print("Verified session restoration.",flush=True)
            finally:
                w.close()
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(10)


if __name__ == "__main__":
    main()
