"""Guarded interactive driver for the agent files acceptance tests on Windows.

All input is addressed to a copy of the development build with a new profile.
The live option uses the existing OpenAI key only against api.openai.com.
See README.md for the synthetic fixtures, commands and verification steps.
"""
import argparse
import ctypes
import io
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import threading
import time

import win32api
import win32clipboard as clip
import win32con as wc
import win32gui as gui
import win32ui
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "parallel"))
import windows as native

native.OUT = native.REPO / "target" / "agent-runs"
USER = ctypes.windll.user32
duplicate = ctypes.windll.ole32.OleDuplicateData
duplicate.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint]
duplicate.restype = ctypes.c_void_p
USER.SetClipboardData.argtypes = [ctypes.c_uint, ctypes.c_void_p]
USER.SetClipboardData.restype = ctypes.c_void_p


def open_clipboard(hwnd):
    for attempt in range(25):
        try:
            clip.OpenClipboard(hwnd)
            return
        except clip.error:
            if attempt == 24:
                raise
            time.sleep(.04)


class Desktop(native.Window):
    def resize_to(self, width, height):
        self.verify(self.hwnd)
        scale = USER.GetDpiForWindow(self.hwnd) / 96
        l, t, r, b = gui.GetWindowRect(self.hwnd)
        _, _, w, h = gui.GetClientRect(self.hwnd)
        gui.SetWindowPos(self.hwnd, wc.HWND_TOP, 24, 24,
                         round(width*scale) + r-l-w, round(height*scale) + b-t-h, wc.SWP_SHOWWINDOW)
        time.sleep(.45)
        print(self.info(), flush=True)

    def xy(self, x, y):
        scale = USER.GetDpiForWindow(self.hwnd) / 96
        return round(x*scale), round(y*scale)

    def snap(self, name):
        if not name.replace("-", "").replace("_", "").isalnum():
            raise ValueError("Invalid screenshot name")
        time.sleep(.42)
        self.verify(self.hwnd)
        _, _, width, height = gui.GetClientRect(self.hwnd)
        handle = gui.GetDC(self.hwnd)
        src = win32ui.CreateDCFromHandle(handle)
        tmp = src.CreateCompatibleDC()
        bitmap = win32ui.CreateBitmap()
        bitmap.CreateCompatibleBitmap(src, width, height)
        prev = tmp.SelectObject(bitmap)
        try:
            if not USER.PrintWindow(self.hwnd, tmp.GetSafeHdc(), 3):
                raise OSError("PrintWindow failed")
            image = Image.frombuffer("RGB", (width, height), bitmap.GetBitmapBits(True), "raw", "BGRX", 0, 1)
            if not image.getbbox():
                raise OSError("Empty frame")
            image.save(self.root / f"{name}.png")
            # A second native capture region for reading the dock at 150% DPI.
            if name == "latest":
                image.crop((max(0, width - self.xy(475, 0)[0]), 0, width, height)).save(self.root / "dock.png")
                # Capture document and dock separately from the native path bar.
                image.crop((0, self.xy(0, 76)[1], width, height - self.xy(0, 30)[1])).save(self.root / "content.png")
                image.thumbnail((1360, 900))
                image.save(self.root / "logical.png")
        finally:
            tmp.SelectObject(prev)
            gui.DeleteObject(bitmap.GetHandle())
            tmp.DeleteDC()
            src.DeleteDC()
            gui.ReleaseDC(self.hwnd, handle)

    def enable_reload(self):
        # The local file path wraps differently in each checkout. Find the
        # last outlined button in the light site panel before the timed edit.
        self.snap("reload")
        with Image.open(self.root / "reload.png") as image:
            left, top = self.xy(139, 310)
            right, bottom = self.xy(417, 495)
            lines = []
            for y in range(top, bottom):
                row = [image.getpixel((x, y)) for x in range(left, right, 7)]
                if 185 < min(row[0]) < 248 and row.count(row[0]) == len(row):
                    lines.append(y)
        height = self.xy(0, 24)[1]
        pairs = [(a, b) for a, b in zip(lines, lines[1:]) if abs(b-a-height) <= 3]
        if not pairs:
            raise RuntimeError("Reload button outline missing in reload.png")
        self.click((left + right) // 2, sum(pairs[-1]) // 2)

    def activate(self):
        self.verify(self.hwnd)
        if gui.GetForegroundWindow() != self.hwnd:
            from win32com.client import Dispatch
            Dispatch("WScript.Shell").AppActivate(self.pid)
            time.sleep(.15)
            if gui.GetForegroundWindow() != self.hwnd:
                # Foreground locking can reject SetForegroundWindow even on our
                # own new process. Click empty title chrome only after a hit test.
                flags = wc.SWP_NOSIZE | wc.SWP_NOMOVE | wc.SWP_SHOWWINDOW
                old = gui.GetCursorPos()
                point = gui.ClientToScreen(self.hwnd, self.xy(793, 14))
                try:
                    gui.SetWindowPos(self.hwnd, wc.HWND_TOPMOST, 0, 0, 0, 0, flags)
                    time.sleep(.15)
                    if gui.WindowFromPoint(point) != self.hwnd:
                        raise RuntimeError("Test chrome is obscured")
                    win32api.SetCursorPos(point)
                    if gui.GetCursorPos() != point or gui.WindowFromPoint(point) != self.hwnd:
                        raise RuntimeError("Test browser moved")
                    win32api.mouse_event(wc.MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
                    win32api.mouse_event(wc.MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
                finally:
                    gui.SetWindowPos(self.hwnd, wc.HWND_NOTOPMOST, 0, 0, 0, 0, flags)
                    if gui.GetCursorPos() == point:
                        win32api.SetCursorPos(old)
        time.sleep(.16)
        self.foreground()

    def foreground(self):
        self.verify(self.hwnd)
        if gui.GetForegroundWindow() != self.hwnd:
            raise RuntimeError("Test browser does not have focus. No shortcut sent.")

    def ctrl(self, letter):
        self.foreground()
        if any(win32api.GetAsyncKeyState(v) & 0x8000 for v in (wc.VK_CONTROL, wc.VK_MENU, wc.VK_SHIFT)):
            raise RuntimeError("Another key is in use")
        vk = ord(letter.upper())
        win32api.keybd_event(wc.VK_CONTROL, 0, 0, 0)
        try:
            self.foreground()
            win32api.keybd_event(vk, 0, 0, 0)
            win32api.keybd_event(vk, 0, wc.KEYEVENTF_KEYUP, 0)
        finally:
            win32api.keybd_event(wc.VK_CONTROL, 0, wc.KEYEVENTF_KEYUP, 0)
        time.sleep(.32)

    def fixture(self, path):
        directory = samples(self.root).resolve()
        src = (directory / path).resolve(strict=True)
        if not src.is_relative_to(directory):
            raise ValueError("Expected a synthetic fixture")
        return src

    def pick(self, names, save=False):
        """Select existing fixtures in the native common dialog by HWND."""
        def find():
            windows = []
            def visit(hwnd, _):
                if gui.IsWindowVisible(hwnd) and gui.GetClassName(hwnd) == "#32770":
                    try:
                        self.verify(hwnd)
                    except RuntimeError:
                        return
                    windows.append(hwnd)
            gui.EnumWindows(visit, None)
            return windows[0] if len(windows) == 1 else None
        dialog = native.wait(find, 6)
        time.sleep(.28)
        edits = []
        def inspect(hwnd, _):
            if gui.GetClassName(hwnd) == "Edit" and gui.IsWindowVisible(hwnd):
                edits.append(hwnd)
        gui.EnumChildWindows(dialog, inspect, None)
        if not edits:
            raise RuntimeError("No edit control in test dialog")
        # The file or folder name edit is below the search and address boxes.
        edit = max(edits, key=lambda x:gui.GetWindowRect(x)[1])
        self.verify(edit)
        if save:
            if Path(names).name != names:
                raise ValueError("A simple new filename is required")
            dst = self.root / names
            if dst.exists():
                raise ValueError("Test destination exists")
            name = str(dst)
        else:
            paths = [str(self.fixture(p)) for p in names.split("|")]
            name = paths[0] if len(paths) == 1 else " ".join(f'"{p}"' for p in paths)
        gui.SendMessage(edit, wc.WM_SETTEXT, 0, name)
        time.sleep(.2)
        self.verify(dialog)
        gui.PostMessage(gui.GetDlgItem(dialog,1),wc.BM_CLICK,0,0)
        time.sleep(.72)
        if (not save and len(paths)==1 and Path(paths[0]).is_dir()
                and gui.IsWindow(dialog) and gui.IsWindowVisible(dialog)):
            self.verify(dialog)
            gui.PostMessage(gui.GetDlgItem(dialog,1),wc.BM_CLICK,0,0)
            time.sleep(.7)
        if gui.IsWindow(dialog) and gui.IsWindowVisible(dialog):
            raise RuntimeError("Test dialog still open")

    def paste(self, kind, value):
        if kind == "text":
            fmt, data = wc.CF_UNICODETEXT, value
        elif kind == "files":
            files = [str(self.fixture(p)) for p in value.split("|")]
            fmt = wc.CF_HDROP
            data = struct.pack("<Iiiii", 20, 0, 0, 0, 1) + ("\0".join(files) + "\0\0").encode("utf-16le")
        elif kind == "dib":
            out = io.BytesIO()
            Image.open(self.fixture(value)).convert("RGB").save(out, "BMP")
            fmt, data = wc.CF_DIB, out.getvalue()[14:]
        elif kind == "png":
            fmt, data = clip.RegisterClipboardFormat("PNG"), self.fixture(value).read_bytes()
        else:
            raise ValueError("Unknown format")
        self.foreground()
        # OleGetClipboard can be a delayed reference to the current clipboard.
        # Take an in-memory copy of every format before changing anything.
        previous = []
        open_clipboard(self.hwnd)
        try:
            current = clip.EnumClipboardFormats(0)
            while current:
                handle = duplicate(clip.GetClipboardDataHandle(current), current, 0)
                if not handle:
                    raise RuntimeError("Clipboard cannot be preserved. Skipping paste.")
                previous.append((current, handle))
                current = clip.EnumClipboardFormats(current)
            clip.EmptyClipboard()
            clip.SetClipboardData(fmt, data)
            stamp = USER.GetClipboardSequenceNumber()
        finally:
            clip.CloseClipboard()
        try:
            self.ctrl("v")
            time.sleep(.65)
        finally:
            # Never overwrite a newer copy from another program.
            open_clipboard(self.hwnd)
            try:
                if USER.GetClipboardSequenceNumber() == stamp:
                    clip.EmptyClipboard()
                    for old_format, handle in previous:
                        if not USER.SetClipboardData(old_format, handle):
                            raise OSError("Clipboard format could not be restored")
            finally:
                clip.CloseClipboard()

    def command(self, cmd):
        op, _, arg = cmd.strip().partition(" ")
        if op == "snap":
            self.snap(arg or "latest")
        elif op == "enable-reload":
            self.enable_reload()
        elif op == "front":
            self.activate()
        elif op == "resize":
            self.resize_to(*map(int, arg.split()))
        elif op in ("click", "move", "right"):
            getattr(self, op)(*self.xy(*map(int, arg.split())))
        elif op == "wheel":
            x, y, clicks = map(int,arg.split())
            pt = self.xy(x,y)
            self.move(*pt)
            time.sleep(.12)
            screen = gui.ClientToScreen(self.hwnd,pt)
            self.post(wc.WM_MOUSEWHEEL, win32api.MAKELONG(0,120*clicks & 0xffff), win32api.MAKELONG(*screen))
            time.sleep(.22)
        elif op == "ctrl":
            self.ctrl(arg)
        elif op in ("pick","save"):
            self.pick(arg, op == "save")
        elif op == "text":
            self.type(arg)
        elif op == "key":
            self.key(arg)
        elif op == "paste":
            self.paste(*arg.split(" ", 1))
        elif op == "wait":
            time.sleep(float(arg))
        elif op == "info":
            print(self.info(), flush=True)
        else:
            raise ValueError("Unrecognised native test command")


def samples(directory):
    fixture = directory / "demo"
    return fixture if fixture.is_dir() else native.OUT / "demo"


def serve_tariff(directory):
    # One page only. Nothing from the parent, documents or mock API is served.
    page=(samples(directory) / "site/index.html").read_bytes()
    class Tariff(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != "/":
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type","text/html; charset=utf-8")
            self.send_header("Content-Length",str(len(page)))
            self.end_headers()
            self.wfile.write(page)
        def log_message(self,*args):
            pass
    server=ThreadingHTTPServer(("127.0.0.1",0),Tariff)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    return server


def launch(options):
    directory = native.folder(options.name)
    profile = native.profile(directory)
    executable = directory / "ternlet.exe"
    profile.mkdir(parents=True, exist_ok=options.resume)
    settings = profile / "settings.json"
    server = None
    site=serve_tariff(directory) if options.site else None
    if options.live:
        if not os.environ.get("OPENAI_API_KEY") or options.resume:
            raise ValueError("The live probe requires an existing key and a new test profile")
        base, model_id = "https://api.openai.com/v1", "gpt-4.1-mini"
    elif options.offline:
        base, model_id = "http://127.0.0.1:1/v1", "fixture"
    else:
        import model
        data = directory / ("mock-" + str(time.time_ns()))
        server = model.start(data)
        base = native.read(data / "ready.json")["baseUrl"]
        if not base.startswith("http://127.0.0.1:"):
            raise ValueError("Test API must use loopback")
        model_id = "fixture"
        native.write(directory / "mock.json", {"folder": data.name})
    if options.resume:
        config = native.read(settings)
        if not config["directApi"]["baseUrl"].startswith("http://127.0.0.1:"):
            raise ValueError("Only offline profiles can be resumed")
        config["directApi"]["baseUrl"] = base
    else:
        config = dict(restoreSession=True, darkMode=options.dark, edgeImportDismissed=True,
                      selectedAgent="directApi", directApi=dict(baseUrl=base, model=model_id, apiKey=""),
                      autoUpdate=dict(autoCheck=False), approvalTimeoutSecs=300, autoApproveReadonly=True,
                      agentAttentionSound=False, agentAttentionTaskbar=False, showBookmarksBar=False,
                      dock={"width": options.dock}, defaultTools={"vision": not options.no_vision})
        tabs=[{"url":"ternlet://newtab","title":"New tab"}]
        if site:
            tabs.append({"url":f"http://127.0.0.1:{site.server_port}/","title":"Harbour tariff"})
        native.write(profile / "session.json", {"activeIndex": 0, "tabs": tabs})
    native.write(settings, config)
    shutil.copy2(native.REPO / "target/debug/ternlet.exe", executable)
    env = os.environ.copy()
    for k in ("ANTHROPIC_API_KEY", "GEMINI_API_KEY", "WEBVIEW2_USER_DATA_FOLDER",
              "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER"):
        env.pop(k, None)
    if not options.live:
        env.pop("OPENAI_API_KEY", None)
    env.update(LOCALAPPDATA=str(directory), APPDATA=str(directory), RUST_LOG="warn",
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"')
    with (directory / "app.log").open("wb") as log:
        proc = subprocess.Popen([str(executable)], cwd=directory, env=env, stdout=log,
                                stderr=log, creationflags=subprocess.CREATE_NO_WINDOW)
    native.write(directory / "instance.json", {"pid": proc.pid, "started": native.psutil.Process(proc.pid).create_time()})
    ui = Desktop(options.name)
    ui.resize_to(1360, 848)
    time.sleep(1.3)
    ui.snap("start")
    try:
        proc.wait()
    finally:
        if site:
            site.shutdown()
            site.server_close()
        if server:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("commands", nargs="*")
    parser.add_argument("--launch", action="store_true")
    parser.add_argument("--dark", action="store_true")
    parser.add_argument("--dock", type=int, default=460)
    parser.add_argument("--no-vision", action="store_true")
    parser.add_argument("--live", action="store_true")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--site", action="store_true")
    parser.add_argument("--resume", action="store_true")
    args = parser.parse_args()
    if args.launch:
        launch(args)
    else:
        ui = Desktop(args.name)
        for command in args.commands:
            if command == "close":
                ui.post(wc.WM_CLOSE)
                break
            ui.command(command)
