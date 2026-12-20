"""Time native attachments and artifact reloads, on a fresh Windows profile.

python -B tests/performance/documents.py <unused-name> <path-to-ternlet.exe>

Use the agent-files/README.md prerequisites and a 150% desktop. The picker
opens a real Windows dialog. Input targets only the copied executable and its
dialog. No global pointer, keyboard shortcuts, clipboard or provider account.
The result is target/agent-runs/<name>/documents.json. Match perf_counter_ns
markers to the optional perf.csv from an instrumented build in the same folder.
File observations include polling and session persistence; they are not paint
times. There is no speed threshold on this functional benchmark.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager, ExitStack
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "agent-files"))
import model  # noqa: E402
from journey import Journey  # noqa: E402
from native import Desktop, gui, native, serve_tariff, wc, win32api  # noqa: E402

PAGES = 256
FILES = ("log.txt", "manifest.pdf", "sample.png")
IMPORT_TEXT = "Check the last manifest page and confirm the delivery log."
RELOAD_TEXT = "Keep this next edit in the draft while the report reloads."


def large_documents(folder):
    """Fixed inputs within the normal snapshot, PDF and extraction limits."""
    import pymupdf

    with (folder / FILES[0]).open("xb") as log:
        block = b"HARBOUR-LOG  Dock 14  Departure 09:30  Delivered 164\n"
        log.write((block * (1 + 1024 * 1024 // len(block)))[: 1024 * 1024] * 12)
    with pymupdf.open() as pdf:
        for i in range(1, PAGES + 1):
            page = pdf.new_page(width=540, height=405)
            lines = [f"MANIFEST-{i:04d}"] + [
                f"Pier {pier:02d}    Shift {i}    Confirmed deliveries {i + pier}"
                for pier in range(1, 21)
            ]
            page.insert_text((32, 32), "\n".join(lines), fontsize=11)
        with (folder / FILES[1]).open("xb") as out:
            out.write(pdf.tobytes(no_new_id=True, deflate=True))


def wait_for(test, seconds=15):
    end = time.perf_counter() + seconds
    while time.perf_counter() < end:
        if result := test():
            return result
        time.sleep(0.01)
    raise RuntimeError(f"Timed out while waiting for {test.__name__}")


def picker(ui):
    dialogs = []

    def visit(hwnd, _):
        if gui.IsWindowVisible(hwnd) and gui.GetClassName(hwnd) == "#32770":
            try:
                ui.verify(hwnd)
            except RuntimeError:
                return
            dialogs.append(hwnd)

    gui.EnumWindows(visit, None)
    if len(dialogs) == 1:
        return dialogs[0]


class Documents(Journey):
    def __init__(self, name, executable):
        self.binary = Path(executable).resolve(strict=True)
        if not self.binary.is_file() or self.binary.suffix.lower() != ".exe":
            raise ValueError("Provide the Ternlet executable to copy")
        if native.folder(name).resolve().parent != model.RUNS:
            raise ValueError("Expected the agent-files benchmark directory")
        super().__init__(name)
        self.index = 0
        self.data = self.root / "model"
        self.markers = {}
        self.keys = {}
        self.memory = []
        self.evidence = dict(
            status="failed",
            markers_ns=self.markers,
            chars_ns=self.keys,
            memory=self.memory,
            clock="perf_counter_ns",
        )

    def mark(self, name):
        self.markers[name] = time.perf_counter_ns()

    def resources(self, stage):
        host = self.ui.process.memory_info()
        self.memory.append(
            dict(
                stage=stage,
                ns=time.perf_counter_ns(),
                available=native.psutil.virtual_memory().available,
                host_rss=host.rss,
                host_private=host.vms,
                host_peak_private=getattr(host, "peak_vms", None) or host.peak_pagefile,
                host_peak_rss=getattr(host, "peak_rss", None) or host.peak_wset,
            )
        )

    def prepare_tabs(self, stack, server):
        site = serve_tariff(self.root)
        stack.callback(site.server_close)
        stack.callback(site.shutdown)
        return [
            dict(url="ternlet://newtab", title="New tab"),
            dict(url=f"http://127.0.0.1:{site.server_port}/", title="Harbour tariff"),
        ]

    @contextmanager
    def launch(self):
        with ExitStack() as stack:
            server = model.start(self.data)
            stack.callback(server.server_close)
            stack.callback(server.shutdown)
            if not server.base_url.startswith("http://127.0.0.1:"):
                raise RuntimeError("Only a keyless loopback fixture is allowed")
            self.profile.mkdir(parents=True)
            native.write(
                self.profile / "settings.json",
                dict(
                    restoreSession=True,
                    darkMode=False,
                    edgeImportDismissed=True,
                    autoUpdate=dict(autoCheck=False, autoDownload=False),
                    selectedAgent="directApi",
                    directApi=dict(baseUrl=server.base_url, model="fixture", apiKey=""),
                    agentAttentionSound=False,
                    agentAttentionTaskbar=False,
                    showBookmarksBar=False,
                    dock={"width": 460},
                    autoApproveReadonly=True,
                    defaultTools=dict(vision=True),
                ),
            )
            native.write(
                self.profile / "session.json", dict(activeIndex=0, tabs=self.prepare_tabs(stack, server))
            )
            copy = self.root / "ternlet.exe"
            shutil.copy2(self.binary, copy)
            with copy.open("rb") as stream:
                self.evidence["binary_sha256"] = hashlib.file_digest(stream, "sha256").hexdigest()
            env = {
                k: v
                for k, v in os.environ.items()
                if not k.startswith("WEBVIEW2_") and not k.endswith("_API_KEY")
            }
            env.update(
                LOCALAPPDATA=str(self.root),
                APPDATA=str(self.root),
                TERNLET_PERF="1",
                RUST_LOG="warn",
                WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"',
            )
            startup = subprocess.STARTUPINFO()
            startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
            startup.wShowWindow = wc.SW_SHOWNOACTIVATE
            log = stack.enter_context((self.root / "app.log").open("wb"))
            proc = subprocess.Popen(
                [str(copy)],
                cwd=self.root,
                env=env,
                stdout=log,
                stderr=log,
                creationflags=subprocess.CREATE_NO_WINDOW,
                startupinfo=startup,
            )
            self.ui = None
            try:
                native.write(
                    self.root / "instance.json",
                    dict(pid=proc.pid, started=native.psutil.Process(proc.pid).create_time()),
                )
                self.ui = ui = Desktop(self.name)
                ui.verify(ui.hwnd)
                left, top, right, bottom = gui.GetWindowRect(ui.hwnd)
                _, _, w, h = gui.GetClientRect(ui.hwnd)
                width, height = ui.xy(1360, 848)
                gui.SetWindowPos(
                    ui.hwnd,
                    wc.HWND_BOTTOM,
                    0,
                    0,
                    width + right - left - w,
                    height + bottom - top - h,
                    wc.SWP_SHOWWINDOW | wc.SWP_NOACTIVATE,
                )
                time.sleep(2.5)
                info = ui.info()
                if info["client"] != (0, 0, width, height) or info["dpi"] != 144:
                    raise RuntimeError("Calibrate the private window at 1360x848 on a 150% desktop")
                self.resources("warm")
                yield
            except Exception:
                if self.ui and proc.poll() is None:
                    self.ui.snap("failure")
                raise
            finally:
                if proc.poll() is None:
                    if self.ui:
                        self.ui.post(wc.WM_CLOSE)
                    try:
                        proc.wait(timeout=12)
                    except subprocess.TimeoutExpired:
                        proc.terminate()  # Only this Popen's private copy.
                        proc.wait(timeout=8)
                        raise
            if proc.returncode:
                raise RuntimeError(f"Test copy exited with {proc.returncode}")

    def submit(self, label):
        code = (win32api.MapVirtualKey(wc.VK_RETURN, 0) << 16) | 1
        self.mark(label)
        self.ui.post(wc.WM_KEYDOWN, wc.VK_RETURN, code)
        self.ui.post(wc.WM_KEYUP, wc.VK_RETURN, code | 0xC0000000)

    def draft_during(self, label, text, ready):
        """Post unsent input at 25 ms intervals and observe one milestone."""
        keys = self.keys[label] = []
        start = time.perf_counter()
        while len(keys) < len(text) or label not in self.markers:
            elapsed = time.perf_counter() - start
            if elapsed > 20:
                raise RuntimeError(f"Missing observation {label}")
            if label not in self.markers and ready():
                self.mark(label)
            if len(keys) < len(text) and elapsed >= 0.025 * len(keys):
                # The loopback model can hold Python's GIL while decoding a
                # batch. Finish the process and window identity checks before
                # taking the input timestamp, just as in bench.Run.type_for.
                self.ui.verify(self.ui.hwnd)
                character = ord(text[len(keys)])
                keys.append(time.perf_counter_ns())
                gui.PostMessage(self.ui.hwnd, wc.WM_CHAR, character, 1)
            time.sleep(0.005)
        # Exact restoration comes from the debounced writer. It is not part
        # of the input or import timing window.
        return native.wait(lambda: next((s for s in self.chats() if s["draft"] == text), None))

    def stage_documents(self):
        self.do("click 1080 688", "click 935 749", "click 997 514")
        dialog = native.wait(lambda: picker(self.ui), 6)
        cache = self.profile / "attachments"
        with ThreadPoolExecutor(max_workers=1) as worker:
            # Desktop.pick verifies each HWND. Its final sleep must not delay
            # the typing probe, which starts as soon as the dialog closes.
            selected = worker.submit(self.ui.pick, "|".join(FILES))
            wait_for(lambda: not gui.IsWindow(dialog) or not gui.IsWindowVisible(dialog))
            self.mark("picker_closed")
            time.sleep(0.025)
            self.draft_during(
                "snapshots", IMPORT_TEXT, lambda: len(list(cache.glob("*.snapshot"))) == len(FILES)
            )
            selected.result()
        self.resources("imported")
        native.wait(lambda: any(len(chat["files"]["draft"]) == len(FILES) for chat in self.chats()))
        saved = next(s for s in self.chats() if s["draft"] == IMPORT_TEXT)
        files = {f["name"]: f for f in saved["files"]["draft"]}
        assert set(files) == set(FILES)
        for name, file in files.items():
            source = self.root / "demo" / name
            assert file["retained"] and file["size"] == source.stat().st_size
            with source.open("rb") as stream:
                expected = hashlib.file_digest(stream, "sha256").digest()
            with (cache / (file["id"] + ".snapshot")).open("rb") as stream:
                assert hashlib.file_digest(stream, "sha256").digest() == expected
        self.evidence["attachment_bytes"] = sum(f["size"] for f in files.values())
        self.evidence["pdf_pages"] = PAGES
        ref = "att_" + files[FILES[1]]["id"][:8]
        end = f"MANIFEST-{PAGES:04d}"
        self.plan(
            dict(
                tool="ternlet_local_attachment",
                args=dict(id=ref, section=PAGES),
                contains=["HARBOUR-LOG", "MANIFEST-0001", end, str(self.root), IMPORT_TEXT],
            ),
            dict(text="Manifest verified.", contains=[end]),
        )
        return files

    def verify_documents(self):
        assert self.request(True, True, False, False, True, images=1)["files"] == 2
        self.request(True, images=1)
        self.mark("section_verified")
        self.sent("Manifest verified.")
        self.resources("sent")

    def attachments(self):
        self.stage_documents()
        self.submit("documents_submit")
        self.verify_documents()
        # A fresh chat keeps the same tab but clears the sensitive turn.
        self.do("click 1314 137", "wait .8")

    def artifact(self):
        source = (
            "<!doctype html><meta charset=utf-8><title>Dispatch 164</title>"
            "<h1>Signed deliveries</h1><table>"
            + "".join(f"<tr><td>Pier {i}</td><td>164</td></tr>" for i in range(1200))
            + "</table>"
        )
        self.evidence["artifact_bytes"] = len(source.encode())
        self.plan(
            dict(
                tool="ternlet_local_files_change",
                args=dict(action="create", workspace="artifacts", path="dispatch.html", content=source),
            ),
            dict(text="Ready.", contains=["dispatch.html"]),
        )
        self.do("click 1080 688", "text Create the dashboard.")
        self.submit("create_submit")
        directory = self.profile / "artifacts"
        file = wait_for(lambda: next(directory.glob("*/dispatch.html"), None))
        self.mark("created")
        self.request()
        self.request(True)
        self.sent("Ready.")
        assert file.read_text(encoding="utf-8") == source

        def session():
            return native.read(self.profile / "session.json")

        assert len(session()["tabs"]) == 2  # A card never opens its own file.
        self.do("click 962 387")
        native.wait(
            lambda: len(session()["tabs"]) == 3 and session()["tabs"][2]["title"] == "Dispatch 164"
        )
        self.do(
            "wait .6",
            "click 114 56",
            "enable-reload",
            "wait .5",
            "snap watching",
            "click 958 657",
            "wait .8",
        )
        native.wait(lambda: session()["activeIndex"] == 0)
        self.plan(
            dict(
                tool="ternlet_local_files_change",
                args=dict(
                    action="edit",
                    workspace="artifacts",
                    path="dispatch.html",
                    before="<title>Dispatch 164</title>",
                    after="<title>Signed 164</title>",
                ),
            ),
            dict(text="Edited.", contains=["dispatch.html", "Change declined"]),
        )
        self.do("click 1080 688", "text Change the title.")
        original = file.stat().st_mtime_ns
        self.submit("edit_submit")
        wait_for(lambda: file.stat().st_mtime_ns != original)
        self.mark("edited")
        # Poll metadata rather than holding session.json open during a
        # Windows atomic replace. Read each new revision once.
        index = self.profile / "session.json"
        last_read = None

        def reloaded():
            nonlocal last_read
            stamp = index.stat().st_mtime_ns
            if stamp != last_read:
                last_read = stamp
                return session()["tabs"][2]["title"] == "Signed 164"
            return False

        self.draft_during("reloaded", RELOAD_TEXT, reloaded)
        self.request()
        self.request(True, False)
        self.sent("Edited.")
        assert session()["activeIndex"] == 0
        assert file.read_text(encoding="utf-8") == source.replace("Dispatch 164", "Signed 164")
        self.resources("reloaded")

    def images(self):
        """One synthetic PNG and a real screenshot of the loopback tariff page."""
        try:
            with self.launch():
                self.do(
                    "click 935 749",
                    "click 997 514",
                    "pick sample.png",
                    "wait .8",
                    "click 935 749",
                    "click 1016 570",
                    "click 1123 598",
                )
                self.resources("attached")
                self.plan(
                    dict(tool="browser_capture_screenshot", args=dict(tabId=2)),
                    dict(text="Both images received.", contains=['"imageIncluded":true', '"path":']),
                )
                self.send("Compare my chart with the shared tariff tab.")
                original = self.request(images=1)
                self.resources("submitted")
                combined = self.request(True, False, images=2)
                self.sent("Both images received.")
                self.resources("captured")

                def images_in(record):
                    return [
                        part
                        for message in record["messages"]
                        for part in message["content"]
                        if part["type"] == "image_url"
                    ]

                (png,) = images_in(original)
                pair = images_in(combined)
                assert pair[0] == png and pair[1]["sha256"] != png["sha256"]
                self.evidence.update(image_bytes=[part["bytes"] for part in pair])
                self.do("click 1314 137", "wait 2")
                self.resources("new_chat")
            raw = (self.profile / "chats.json").read_text(encoding="utf-8-sig")
            assert "Both images received." in raw and "base64," not in raw
            assert len(list((self.profile / "attachments").glob("*.snapshot"))) == 1
            self.evidence["status"] = "passed"
        finally:
            model.write_json(self.root / "images.json", self.evidence)
            print(self.root / "images.json", self.evidence["status"], self.evidence.get("image_bytes"))

    def run(self):
        try:
            large_documents(self.root / "demo")
            with self.launch():
                self.attachments()
                self.artifact()
            self.evidence["status"] = "passed"
        finally:
            pairs = [
                ("picker_closed", "snapshots"),
                ("documents_submit", "section_verified"),
                ("create_submit", "created"),
                ("edit_submit", "edited"),
                ("edited", "reloaded"),
            ]
            self.evidence["observed_ms"] = {
                stop: round((self.markers[stop] - self.markers[start]) / 1e6, 2)
                for start, stop in pairs
                if stop in self.markers
            }
            self.evidence["chars_before_observation"] = {
                name: sum(tick < self.markers[name] for tick in ticks)
                for name, ticks in self.keys.items()
                if name in self.markers
            }
            model.write_json(self.root / "documents.json", self.evidence)
            print(self.root / "documents.json", self.evidence["status"], self.evidence["observed_ms"])


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Keep assertions enabled for this benchmark")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("executable", type=Path)
    parser.add_argument(
        "--images", action="store_true", help="Measure the attachment and screenshot path"
    )
    args = parser.parse_args()
    trial = Documents(args.name, args.executable)
    if args.images:
        trial.images()
    else:
        trial.run()
