"""Offline acceptance checks against an isolated Windows Ternlet build.

Use a new run name. These opt-in desktop checks require a quiet unlocked
desktop. The clipboard and OLE cases use real system facilities.
"""
import argparse
import contextlib
import json
from pathlib import Path
import subprocess
import sys
import time

from native import Desktop, HERE, gui, native, wc
from model import write_json


class Journey:
    def __init__(self, name):
        self.name = name
        self.root = native.folder(name)
        self.root.mkdir(parents=True, exist_ok=False)
        self.profile = native.profile(self.root)
        subprocess.run([sys.executable, "-B", HERE / "fixtures.py",
                        "--output", self.root / "demo"], check=True)

    @contextlib.contextmanager
    def open(self, *flags):
        # The launcher binds to a new loopback port and strips provider keys.
        if "--live" in flags:
            raise RuntimeError("Only offline journeys are supported")
        start = self.root / "start.png"
        before = start.stat().st_mtime_ns if start.exists() else None
        proc = subprocess.Popen([sys.executable, "-B", HERE / "native.py", self.name,
                                 "--launch", *flags], creationflags=subprocess.CREATE_NO_WINDOW)
        def ready():
            if proc.poll() is not None:
                raise RuntimeError(f"Launcher exited with {proc.returncode}")
            return start.exists() and start.stat().st_mtime_ns != before
        native.wait(ready, 40)
        self.ui = Desktop(self.name)
        try:
            self.data = self.root / native.read(self.root / "mock.json")["folder"]
            self.index = 0
            self.ui.activate()
            # Windows can maximize the frame on activation. Restore only our
            # own verified frame before relying on any calibrated coordinates.
            if gui.GetWindowPlacement(self.ui.hwnd)[1] == wc.SW_SHOWMAXIMIZED:
                self.ui.verify(self.ui.hwnd)
                gui.ShowWindow(self.ui.hwnd, wc.SW_RESTORE)
                time.sleep(.4)
                self.ui.resize_to(1360, 848)
            info = self.ui.info()
            if info["client"] != (0, 0, *self.ui.xy(1360, 848)) or info["dpi"] != 144:
                raise RuntimeError("Calibrate these coordinates on a disposable 150% desktop first")
            yield
        except Exception:
            self.ui.snap("failure")
            raise
        finally:
            self.ui.post(wc.WM_CLOSE)
            if proc.wait(timeout=20):
                raise RuntimeError("Launcher failed")

    def do(self, *commands):
        for command in commands:
            self.ui.command(command)

    def plan(self, *steps):
        queue = self.data / "queue.json"
        assert not native.read(queue), "Previous plan did not finish"
        write_json(queue, steps)

    def request(self, *matches, images=0, status=200):
        self.index += 1
        path = self.data / f"request-{self.index:04}.json"
        native.wait(path.exists, 18)
        result = native.read(path)
        # Assertions only expose counts and booleans. Request bodies are discarded.
        assert result["matches"] == list(matches), (self.index, result["matches"])
        assert result["status"] == status and result["images"] == images, self.index
        return result

    def send(self, message):
        self.do("click 1080 688", "text " + message, "key return")

    def chats(self):
        path = self.profile / "chats.json"
        return list(native.read(path)["sessions"].values()) if path.exists() else []

    def sent(self, text):
        native.wait(lambda: any(entry.get("Assistant", {}).get("text") == text
                                for chat in self.chats() for entry in chat["entries"]))

    def history(self):
        with self.open("--site"):
            self.do("click 935 749", "click 997 514", "pick summary.pdf",
                    "wait .6", "click 935 749", "click 1016 570", "click 1123 598")
            self.plan(
                dict(tool="browser_read_page", args=dict(tabId=2),
                     contains=["summary.pdf", "164", "Price per delivery", "file:///", str(self.root)]),
                dict(tool="browser_capture_screenshot", args=dict(tabId=2), contains=["17", "SAGE-19"]),
                dict(tool="ternlet_local_attachment", args=dict(section=1),
                     contains=['"imageIncluded":true', '"path":']),
                dict(text="Both sources received.", contains=["Confirmed deliveries", "164"]))
            self.send("Compare my report and price.")
            self.request(True, True, True, False, False)
            self.request(True, True)
            self.request(True, False, images=1)
            self.request(True, True, images=1)
            self.sent("Both sources received.")
            self.do("front", "click 1080 688", "paste files brief.docx|slides.pptx",
                    "wait 1", "snap saved")
            native.wait(lambda: any(len(chat["files"]["draft"]) == 2 for chat in self.chats()))
        raw = (self.profile / "chats.json").read_text(encoding="utf-8-sig")
        assert all(marker not in raw for marker in ["WAVE-53", "Confirmed deliveries", "base64,", "11:35"])
        assert len(list((self.profile / "attachments").glob("*.snapshot"))) == 3
        # A changed source must have no bearing on the saved copy.
        (self.root / "demo" / "brief.docx").write_bytes(b"Changed synthetic source")
        with self.open("--resume"):
            self.do("wait 1", "snap reopened")
            self.plan(dict(text="Restored snapshots received.",
                           contains=["WAVE-53", "11:35", "summary.pdf", "folder-", "file:///"]))
            self.do("click 1080 688", "key return")
            request = self.request(True, True, False, False, False)
            assert request["files"] == 2
            self.sent("Restored snapshots received.")

    def retry(self):
        with self.open("--dark", "--dock", "320"):
            self.plan(dict(error=400, contains=["WAVE-53", "Check this."]),
                      dict(text="Retry received.", contains=["WAVE-53", "Check this."]))
            self.do("click 1140 692", "paste files brief.docx", "paste png sample.png",
                    "paste text Check this.", "snap initial", "key return")
            first = self.request(True, True, images=1, status=400)
            self.do("wait 1.1", "snap rejected", "click 1174 465", "wait .6",
                    "snap restored", "key return")
            second = self.request(True, True, images=1)
            def hashes(record):
                return [p["sha256"] for msg in record["messages"] for p in msg["content"] if "sha256" in p]
            assert hashes(first) == hashes(second) and first["files"] == second["files"] == 1
            self.sent("Retry received.")

    def restore(self):
        # A file-only HTTP failure must still be restorable after restarting.
        with self.open("--site"):
            self.plan(dict(error=400, contains=["WAVE-53"]))
            self.do("click 935 749", "click 997 514", "pick brief.docx",
                    "wait .9", "click 1080 688", "key return")
            assert self.request(True, status=400)["files"] == 1
            native.wait(lambda: any(c.get("failed") for c in self.chats()))
            self.do("snap failed")
        (self.root / "demo/brief.docx").write_bytes(b"Changed synthetic source")
        with self.open("--resume"):
            self.do("wait .6", "snap reopened")
            self.plan(dict(text="Original attachment restored.", contains=["WAVE-53"]))
            self.do("click 1040 323", "wait 1", "snap restored")
            native.wait(lambda: any(len(chat["files"]["draft"]) == 1 for chat in self.chats()), 6)
            self.do("click 1080 688", "key return")
            assert self.request(True)["files"] == 1
            self.sent("Original attachment restored.")

    def no_vision(self):
        with self.open("--no-vision"):
            self.do("click 1080 688", "paste dib sample.png", "text Preserve this draft",
                    "key return", "wait 1", "snap disabled")
            assert not list(self.data.glob("request-*.json"))
            native.wait(lambda: any(c["draft"] == "Preserve this draft" and
                                    len(c["files"]["draft"]) == 1 for c in self.chats()))

    def workspace(self):
        path = self.root / "demo/workspace/draft.md"
        before = path.read_bytes()
        after = before.replace(b"Approval pending", b"Approved for dispatch")
        assert before != after
        listing = dict(tool="ternlet_local_files_list", args={})
        def edit(old, new, **checks):
            return dict(tool="ternlet_local_files_change", **checks, args={
                "action": "edit", "workspace": "$folder", "path": "draft.md",
                "before": old, "after": new,
            })
        change = edit("Approval pending", "Approved for dispatch")
        with self.open("--site"):
            self.do("click 935 749", "click 1003 598", "pick workspace",
                    "snap choose-access", "click 1136 520")
            self.plan(listing, dict(tool="ternlet_local_files_read",
                                    args=dict(path="brief.md", workspace="$folder")),
                      edit("Approval pending", "Approved for dispatch", contains=["BERTH-51", "BAY-29"]),
                      dict(text="Read OK. Write blocked.", contains=["read only"]))
            self.send("Check the folder.")
            self.request()
            self.request()
            self.request(True, False)
            self.request(True)
            self.sent("Read OK. Write blocked.")
            assert path.read_bytes() == before
            self.do("click 1020 658", "click 1136 520", "click 1324 393")
            self.plan(listing, change, dict(text="Declined.", contains=["Change declined"]))
            self.send("Propose an edit.")
            self.request()
            self.request()
            self.do("wait .6", "snap decline", "click 945 320")
            self.request(True)
            self.sent("Declined.")
            assert path.read_bytes() == before
            self.plan(listing, change, dict(text="Approved.", contains=["draft.md", "Change declined"]))
            self.send("Try it again.")
            self.request()
            self.request()
            self.do("wait .6", "snap approve", "wheel 1120 418 -3", "snap diff",
                    "wheel 1120 418 3", "wait .3", "click 1010 320")
            self.request(True, False)
            self.sent("Approved.")
            assert path.read_bytes() == after
            self.plan(listing, edit("Approved for dispatch", "Unexpected after revoke"))
            self.send("Make another change.")
            self.request()
            self.request()
            self.do("wait .7", "click 1020 658", "snap revoke", "click 1134 652",
                    "wait .7", "snap revoked")
            assert path.read_bytes() == after
            # The live notice precedes the debounced session write.
            native.wait(lambda: any(
                len(c["entries"]) >= 2
                and c["entries"][-2].get("ToolCall", {}).get("status") == "Interrupted"
                and c["entries"][-1].get("Notice", {}).get("text") == "Stopped by you."
                for c in self.chats()
            ))
        assert path.read_bytes() == after
        with self.open("--resume"):
            self.plan(listing, dict(text="Checked again.", contains=["folder-", "BERTH-51"]))
            self.send("Check granted folders.")
            self.request()
            self.request(False, False)
            self.sent("Checked again.")
            assert path.read_bytes() == after

    def artifact(self):
        source = ("<!doctype html><meta charset=utf-8><title>Dispatch 164</title>"
                  "<h1>Signed deliveries</h1><p>Harbour</p>"
                  "<details><summary>Total 2,788 DKK</summary>164 × 17 DKK per delivery</details>")
        def session():
            return native.read(self.profile / "session.json")
        def preview(title):
            return len(session()["tabs"]) == 3 and session()["tabs"][2]["title"] == title
        with self.open("--site"):
            self.plan(dict(tool="ternlet_local_files_change", args=dict(action="create",
                           workspace="artifacts", path="dispatch.html", content=source)),
                      dict(text="Ready.", contains=["dispatch.html"]))
            self.send("Create the dashboard.")
            self.request()
            self.request(True)
            self.sent("Ready.")
            files = list((self.profile / "artifacts").glob("*/dispatch.html"))
            assert len(files) == 1 and files[0].read_text(encoding="utf-8") == source
            assert len(session()["tabs"]) == 2  # A card cannot open its own file.
            self.do("snap card", "click 962 387")
            native.wait(lambda: preview("Dispatch 164"))
            self.do("wait .6", "click 114 56", "snap reload", "click 277 369",
                    "wait .5", "click 1082 657", "wait 1")
            assert session()["activeIndex"] == 0
            self.plan(dict(tool="ternlet_local_document", args=dict(screenshot=True),
                           contains=["dispatch.html", "file:///"]),
                      dict(tool="ternlet_local_files_change", args=dict(
                          action="edit", workspace="artifacts", path="dispatch.html",
                          before="<title>Dispatch 164</title>", after="<title>Signed 164</title>"),
                          contains=["Rendered preview"]),
                      dict(text="Edited.", contains=["dispatch.html", "Change declined"]))
            self.send("Check the preview and change its title.")
            assert "ternlet_local_document" in self.request(True, False)["tools"]
            self.request(True, images=1)
            self.request(True, False, images=1)
            self.sent("Edited.")
            native.wait(lambda: preview("Signed 164"))
            assert session()["activeIndex"] == 0  # Reload never steals focus.
            expected = source.replace("Dispatch 164", "Signed 164")
            assert files[0].read_text(encoding="utf-8") == expected
            self.do("wait .6", "snap edited", "click 966 472", "wait .7", "snap reused")
            assert session()["activeIndex"] == 2 and preview("Signed 164")
            self.do("click 964 660", "wait .5")
            self.plan(dict(text="Access checked."))
            self.send("Check current access.")
            assert "ternlet_local_document" not in self.request()["tools"]
            self.sent("Access checked.")
        assert files[0].read_text(encoding="utf-8") == expected

    def webmcp(self):
        # A second execution waits for cancellation. The HTML fixture changes
        # only this disposable tab's title to signal its state to the driver.
        path = self.root / "demo/counter.html"
        script = path.read_text(encoding="utf-8")
        assert script.count("async execute() {") == 1
        path.write_text(script.replace("async execute() {", """async execute(_, {signal}) {
      if (Number(counter.value) === 169) {
        document.title = 'Waiting for stop';
        const fragment = window.wasStopped;
        if (fragment) setTimeout(() => { location.hash = 'details'; }, 800);
        await new Promise((resolve, reject) => {
          const timer = setTimeout(resolve, 12500);
          signal.addEventListener('abort', () => {
            clearTimeout(timer);
            window.wasStopped = true;
            document.title = (fragment ? 'Stopped at anchor ' : 'Cancelled at ') + counter.value;
            reject(new Error('Stopped'));
          }, {once: true});
        });
      }"""), encoding="utf-8")
        def title():
            return native.read(self.profile / "session.json")["tabs"][0]["title"]
        private = ["counter.html", "Confirmed deliveries", "LARCH-87", "file:///", "harbour_add"]
        def check_hidden(answer):
            self.plan(dict(text=answer, contains=private))
            self.send("What is currently shared?")
            result = self.request(*([False] * len(private)))
            assert not any(t.startswith(("ternlet_local_document", "browser_", "tab"))
                           for t in result["tools"])
            self.sent(answer)
        tool = "ternlet_local_document_tool_0"
        with self.open("--site"):
            self.do("ctrl o", "pick counter.html")
            native.wait(lambda: title() == "Confirmed deliveries")
            check_hidden("No document shared.")
            self.do("click 959 749", "snap unshared", "click 1100 515", "wait .9")
            call = dict(tool=tool, args={}, contains=["counter.html", "file:///", "LARCH-87"])
            self.plan(call, dict(text="Denied.", contains=["Local call declined."]))
            self.send("Try running the local tool.")
            assert tool in self.request(True, False, False)["tools"]
            self.do("wait .6", "snap review", "click 945 320")
            self.request(True)
            self.sent("Denied.")
            self.plan(call, dict(text="Added one.", contains=["Confirmed deliveries 169"]))
            self.send("Apply it now.")
            self.request(True, False, False)
            self.do("wait .6", "click 1010 320")
            self.request(True)
            self.sent("Added one.")
            self.plan(call)
            self.send("Try a delayed call.")
            self.request(True, False, False)
            self.do("wait .6", "click 1010 320")
            native.wait(lambda: title() == "Waiting for stop", 6)
            self.do("click 1020 658", "snap revoke", "click 1133 475")
            native.wait(lambda: title() == "Cancelled at 169", 6)
            self.do("click 1324 393", "wait .6", "snap cancelled")
            check_hidden("Access ended.")
            assert title() == "Cancelled at 169"
            self.do("click 959 749", "click 1100 515", "wait .9")
            self.plan(call)
            self.send("Try the last call.")
            self.request(True, False, False)
            self.do("wait .7", "click 1010 320")
            native.wait(lambda: title() == "Stopped at anchor 169", 6)
            self.do("snap fragment")
            check_hidden("Stopped after navigation.")

    def drop(self):
        with self.open("--dark", "--dock", "320"):
            def offer(x, y, filename, accept=True, attempts=3):
                # Stop if another input source is active. Windows can cover a
                # coordinate briefly while its own cursor or tooltip settles.
                def quiet():
                    point = gui.GetCursorPos()
                    time.sleep(1)
                    return point == gui.GetCursorPos()
                native.wait(quiet, 20)
                self.ui.activate()
                self.ui.verify(self.ui.hwnd)
                px, py = self.ui.xy(x, y)
                # Keep the verified test frame above other windows during STA
                # startup. The sender still aborts on a hit-test or input change.
                flags = wc.SWP_NOSIZE | wc.SWP_NOMOVE | wc.SWP_NOACTIVATE
                gui.SetWindowPos(self.ui.hwnd, wc.HWND_TOPMOST, 0, 0, 0, 0, flags)
                try:
                    proc = subprocess.run(["powershell.exe", "-NoProfile", "-STA", "-File", HERE / "drop.ps1",
                                           "-TargetPid", str(self.ui.pid), "-X", str(px), "-Y", str(py),
                                           self.ui.fixture(filename)], capture_output=True,
                                          text=True, timeout=20, creationflags=subprocess.CREATE_NO_WINDOW)
                finally:
                    self.ui.verify(self.ui.hwnd)
                    gui.SetWindowPos(self.ui.hwnd, wc.HWND_NOTOPMOST, 0, 0, 0, 0, flags)
                if proc.returncode not in (0, 2):
                    if attempts > 1 and any(reason in proc.stderr for reason in (
                        "Target changed during hit testing", "Point is covered", "starting OLE coordinates"
                    )):
                        return offer(x, y, filename, accept, attempts-1)
                    raise RuntimeError(proc.stderr)
                result = json.loads(proc.stdout)
                if (attempts > 1 and not result["dataReads"] and result["effect"] == 0
                        and result["reason"] == "Pointer, input or target changed"):
                    return offer(x, y, filename, accept, attempts-1)
                assert result["copied"] == accept and result["clipboardUnchanged"], result
                assert result["dataReads"] and result["cursorRestored"], result
                if not accept:
                    assert result["reason"] == "Target rejected the offer", result
                time.sleep(.8)
            def tabs():
                return native.read(self.profile / "session.json")["tabs"]
            initial = [tab["url"] for tab in tabs()]
            offer(1140, 718, "counter.html")
            offer(1164, 704, "orders.xlsx")
            native.wait(lambda: any([item["name"] for item in c["files"]["draft"]]
                                    == ["counter.html", "orders.xlsx"] for c in self.chats()))
            assert [tab["url"] for tab in tabs()] == initial
            self.ui.snap("attached")
            offer(224, 16, "orders.xlsx", False)
            assert [tab["url"] for tab in tabs()] == initial
            offer(224, 16, "counter.html")
            native.wait(lambda: any(t["url"].endswith("counter.html") for t in tabs()))
            self.ui.snap("opened")
            offer(860, 60, "summary.pdf")
            self.ui.snap("staged")
            assert all(not t["url"].endswith(".pdf") for t in tabs())


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("scenario", choices=["history", "retry", "restore", "no_vision", "drop", "workspace",
                                             "artifact", "webmcp"])
    args = parser.parse_args()
    journey = Journey(args.name)
    getattr(journey, args.scenario)()
    print(f"PASS {args.scenario}", flush=True)
