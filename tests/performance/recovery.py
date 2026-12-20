"""Quit a private Ternlet mid-stream, restore, then block and recover a draft save.

python -B tests/performance/recovery.py <fresh-name> <ternlet.exe>

Uses bench.py's guarded Windows client, loopback ACP fixture and disposable
profile. The two launches are serial. No clipboard or global input needed.
"""

import argparse
from contextlib import ExitStack
import hashlib
from pathlib import Path
import time

import bench
from bench import native, workloads

DRAFT = "Keep this draft"
REOPENED = " after restart"
BLOCKED = " during lock"
RETRY = " and retry"
SAVE_ERROR = b"Cannot save chat history"


def prefix_length(text, chunks):
    """Require an exact, nonempty, unfinished sequence of complete ACP deltas."""
    assert text and len(text) < sum(map(len, chunks))
    offset = 0
    for i, chunk in enumerate(chunks, 1):
        assert text.startswith(chunk, offset), "Missing, reordered or truncated ACP delta"
        offset += len(chunk)
        if offset == len(text):
            return i
    raise AssertionError("Missing partial response")


def check_restored(chat, original, draft):
    assert chat["draft"] == draft
    assert chat["entries"][:-1] == original
    notice = chat["entries"][-1]["Notice"]
    assert notice["is_error"] and notice["text"].startswith("Interrupted.")
    assert chat["historyStart"] >= len(original)


class Recovery(bench.Run):
    def saved(self):
        session = native.read(self.profile / "session.json")
        key = self.tabs[0]["conversationId"]
        assert [t["conversationId"] for t in session["tabs"]] == [key]
        store = native.read(self.file)
        assert not store["history"] and set(store["sessions"]) == {key}
        chat = store["sessions"][key]
        assert chat["agent"] == "customAcp" and not chat["failed"] and not chat["cancelled"]
        assert chat["interrupted"]
        return chat

    def interrupt(self):
        stamp = self.file.stat().st_mtime_ns
        self.prompt(0, self.fixture.prompts[0])
        native.wait(lambda: self.fixture.state(0)["verified"] >= 100)

        # Wait for a periodic save with partial text. The draft must still be pending
        # on close, so a missing shutdown flush cannot pass this check.
        def partial():
            nonlocal stamp
            current = self.file.stat().st_mtime_ns
            if current != stamp:
                stamp = current
                rows = native.read(self.file)["sessions"][self.tabs[0]["conversationId"]]["entries"]
                return rows and rows[-1].get("Assistant", {}).get("text")

        self.before = native.wait(partial)
        self.ui.type(DRAFT)
        assert not self.saved()["draft"] and self.fixture.state(0)["phase"] == "running"

    def check_shutdown(self):
        chat = self.saved()
        assert chat["draft"] == DRAFT
        self.original = chat["entries"]
        assert len(self.original) == 2 and self.original[0]["User"]["text"] == self.fixture.prompts[0]
        partial = self.original[1]["Assistant"]["text"]
        assert partial.startswith(self.before) and len(partial) > len(self.before)
        count = prefix_length(partial, workloads.manuscript(0, self.args.seconds))
        self.result.update(saved_chunks=count, partial_chars=len(partial), pending_draft_flushed=True)

    def await_save(self, stamp, draft):
        # Poll metadata without keeping the destination open across a rename.
        native.wait(lambda: self.file.stat().st_mtime_ns != stamp)
        check_restored(self.saved(), self.original, draft)

    def recover(self):
        self.drafts[0] = DRAFT
        self.resume_typing()
        stamp = self.file.stat().st_mtime_ns
        self.ui.type(REOPENED)
        self.await_save(stamp, DRAFT + REOPENED)
        log = self.folder / "app.log"
        offset = log.stat().st_size
        # On Windows the read handle denies delete sharing. Wait until the
        # app actually reports a failed atomic replacement before releasing it.
        with self.file.open("rb") as held:
            previous = held.read()
            self.ui.type(BLOCKED)
            native.wait(lambda: SAVE_ERROR in log.read_bytes()[offset:], 10)
            assert self.file.read_bytes() == previous
            assert not list(self.profile.glob("chats.*.tmp"))
        self.result.update(restored=True, blocked_save_observed=True, previous_file_intact=True)
        stamp = self.file.stat().st_mtime_ns
        self.ui.type(RETRY)
        self.await_save(stamp, DRAFT + REOPENED + BLOCKED + RETRY)
        self.result["retry_saved_before_quit"] = True

    def run(self):
        binary = self.args.exe.resolve(strict=True)
        self.result = dict(status="failed", sha256=hashlib.sha256(binary.read_bytes()).hexdigest())
        self.file = self.profile / "chats.json"
        try:
            with ExitStack() as stack:
                self.prepare(stack)
                for action in (self.interrupt, self.recover):
                    self.fixture.runs[0].update(ready=False)
                    with bench.launch(self.args.name, binary, False, False) as self.ui:
                        native.wait(lambda: self.fixture.state(0)["ready"], 18)
                        time.sleep(0.85)
                        action()
                        children = self.ui.process.children(recursive=True)
                    native.wait(lambda: not any(child.is_running() for child in children), 20)
                    assert self.fixture.state(0)["turns"] == 1, "The interrupted prompt was replayed"
                    if action == self.interrupt:
                        self.check_shutdown()
                check_restored(self.saved(), self.original, DRAFT + REOPENED + BLOCKED + RETRY)
                self.result.update(status="passed", fixture_turns=1, exact_draft=True)
        finally:
            native.write(self.folder / "recovery.json", self.result)
            print(self.args.name, self.result, flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions for this test")
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("name")
    cli.add_argument("exe", type=Path)
    cli.set_defaults(case="stream", version="candidate", entries=0, calls=1, parts=1, seconds=30)
    args = cli.parse_args()
    root = native.folder(args.name)
    root.mkdir(parents=True, exist_ok=False)
    Recovery(args, root).run()
