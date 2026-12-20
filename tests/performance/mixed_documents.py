"""Run one foreground document turn while a background tab inspects frame parts.

python -B tests/performance/mixed_documents.py <fresh-name> <ternlet.exe>

Uses documents.py's isolated profile and picker. Run serially on a 150% desktop.
The evidence in target/agent-runs/<name>/mixed.json uses perf_counter_ns. Overlap
is checked at the loopback provider, with no delay added to either workload.
"""

import argparse
from pathlib import Path
import uuid

from documents import Documents, IMPORT_TEXT, large_documents, model, native, wait_for
from controls import tap
import workloads

DRAFT = "Keep the confirmed deliveries for tomorrow's report."


def check_chat(chat, prompt, answer, tool, count, draft):
    assert chat["agent"] == "directApi" and chat["draft"] == draft
    assert not any(chat.get(k) for k in ("failed", "cancelled", "interrupted"))
    rows = chat["entries"]
    users = [r["User"] for r in rows if "User" in r]
    assert [u["text"] for u in users] == [prompt]
    assert [r["Assistant"]["text"] for r in rows if "Assistant" in r] == [answer]
    assert rows[-1]["Assistant"]["text"] == answer
    calls = [r["ToolCall"] for r in rows if "ToolCall" in r]
    assert len(calls) == count
    for call in calls:
        assert call["raw_tool_name"] == tool and call["status"] == "Completed"
        assert call["ok"] is not False
        assert not any(k in call for k in ("arguments", "result", "tool_call_id", "bridge_call_id"))
    assert not chat["files"]["draft"]
    assert chat["files"]["lastSubmission"] == users[0]["id"]
    return str(users[0]["id"])


class Mixed(Documents):
    def prepare_tabs(self, stack, server):
        w = self.site = stack.enter_context(
            workloads.start(self.root, ["read"], count=self.calls, parts=self.parts)
        )
        self.doc_id = str(uuid.uuid4())
        self.web_id = w.tabs[0]["conversationId"]
        sessions = dict(w.sessions)
        sessions[self.doc_id] = dict(agent="directApi", directModel="fixture", entries=[])
        native.write(self.profile / "chats.json", dict(sessions=sessions, history=[]))
        document = server.exchange

        # Both tabs use the same provider endpoint. Verify the prompt and
        # attachments on every request before routing it to its own script.
        def exchange(request):
            summary = model.summarize(
                request, [w.prompts[0], IMPORT_TEXT, "HARBOUR-LOG", "MANIFEST-0001"]
            )
            if summary["matches"] == [True, False, False, False] and not (
                summary["images"] or summary["files"]
            ):
                return w.exchange(request)
            if summary["matches"] != [False, True, True, True] or (
                summary["images"],
                summary["files"],
            ) != (1, 2):
                raise ValueError("Mixed or unknown conversation")
            reply = document(request)
            self.mark(f"document_request_{server.index}")
            return reply

        server.exchange = exchange
        return [dict(url="ternlet://newtab", title="New tab", conversationId=self.doc_id), w.tabs[0]]

    def exercise(self):
        w = self.site
        self.files = self.stage_documents()
        self.do("click 316 16")
        session = self.profile / "session.json"
        native.wait(lambda: native.read(session)["activeIndex"] == 1 and w.state(0)["ready"])
        self.do("click 1080 688", "text " + w.prompts[0])
        self.submit("tools_submit")
        wait_for(lambda: w.state(0)["started_ns"])
        tap(self.ui, 100, 16)
        wait_for(lambda: native.read(session)["activeIndex"] == 0)
        self.mark("documents_active")
        self.do("click 1080 688")
        self.submit("documents_submit")
        self.draft_during(
            "both_received",
            DRAFT,
            lambda: "document_request_2" in self.markers and w.state(0)["phase"] == "complete",
        )
        self.verify_documents()
        self.sent(w.expected(0))

    def verify(self):
        w = self.site
        state = w.state(0)
        start, stop = self.markers["documents_submit"], self.markers["document_request_2"]
        assert state["turns"] == 1 and state["requested"] == state["verified"] == self.calls
        assert state["started_ns"] < self.markers["documents_active"] < start
        assert start < self.markers["document_request_1"] < stop < state["finished_ns"], (
            "Document turn did not fit inside the tool run. Increase --calls."
        )
        keys = self.keys["both_received"]
        self.evidence.update(
            tool_ms=round((state["finished_ns"] - state["started_ns"]) / 1e6, 2),
            document_ms=round((stop - start) / 1e6, 2),
            chars_during_both=sum(start <= t < stop for t in keys),
            chars_during_tools=sum(t < state["finished_ns"] for t in keys),
        )
        assert self.evidence["chars_during_both"] > 0
        session = native.read(self.profile / "session.json")
        assert session["activeIndex"] == 0
        assert [t["conversationId"] for t in session["tabs"]] == [self.doc_id, self.web_id]
        store = native.read(self.profile / "chats.json")
        chats = store["sessions"]
        assert not store["history"] and set(chats) == {self.doc_id, self.web_id}
        doc, web = chats[self.doc_id], chats[self.web_id]
        entry = check_chat(doc, IMPORT_TEXT, "Manifest verified.", "local_attachment", 1, DRAFT)
        check_chat(web, w.prompts[0], w.expected(0), "frame_inspect", self.calls, "")
        assert web["unread"] and not web["files"]["messages"]
        sent = doc["files"]["messages"]
        assert set(sent) == {entry} and len(sent[entry]) == len(self.files)
        assert {f["name"]: f for f in sent[entry]} == self.files
        self.evidence.update(
            verified_receipts=dict(background=self.calls, foreground=1),
            exact_draft=True,
            isolated_attachments=True,
            background_unread=True,
        )

    def run(self, calls, parts):
        self.calls, self.parts = calls, parts
        try:
            large_documents(self.root / "demo")
            with self.launch():
                self.exercise()
            self.verify()
            self.evidence["status"] = "passed"
        finally:
            if hasattr(self, "site"):
                self.evidence.update(parts=parts, calls=calls, tools=self.site.state(0))
            path = self.root / "mixed.json"
            model.write_json(path, self.evidence)
            print(
                path,
                self.evidence["status"],
                self.evidence.get("tool_ms"),
                self.evidence.get("document_ms"),
            )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Keep assertions enabled for this benchmark")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("executable", type=Path)
    parser.add_argument("--calls", type=int, default=400)
    parser.add_argument("--parts", type=int, default=64)
    args = parser.parse_args()
    Mixed(args.name, args.executable).run(args.calls, args.parts)
