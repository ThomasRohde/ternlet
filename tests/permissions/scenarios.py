"""Native offline permission tests, 150% Windows desktop. All inputs are synthetic."""
from pathlib import Path
import argparse
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "agent-files"))
from journey import Journey, native
from native import serve_tariff

SITE_TOOLS = """
<script>
const register = () => {
    const api = document.modelContext;
    if (!api || api === window.registered) return;
    window.registered = api;
    for (const [name, read] of [["harbour_quote", true], ["harbour_update", false], ["geometry_eval", true]]) {
        api.registerTool({
            name,
            description: read ? 'Quote a trip based on the provided reference.' : 'Change one sample.',
            annotations: {readOnlyHint:read, destructiveHint:false},
            inputSchema: {type:"object",properties:{reference:{type:"string"},op:{type:"string"}}},
            execute: async ({reference}) => {
                document.title = "Received " + reference;
                return {content:[{type:"text",text:"Fixture ran"}]};
            }
        });
    }
};
register();
setInterval(register, 500);
</script>
"""


class Permissions(Journey):
    def __init__(self, name):
        super().__init__(name)
        with (self.root / "demo/site/index.html").open("a", encoding="utf-8") as page:
            page.write(SITE_TOOLS)

    def title(self):
        return native.read(self.profile / "session.json")["tabs"][1]["title"]

    def trust(self):
        self.do("click 319 16", "wait 1.1", "click 1278 747", "wait .3", "snap menu",
                "click 1160 719", "wait .5", "snap access",
                "click 999 538", "wait .5", "snap trusted", "click 1338 175")

    def clipboard(self):
        # Decline every request. Never set, capture or check the contents of
        # the user's clipboard. This server records only synthetic markers.
        with self.open("--site"):
            self.trust()
            self.plan(dict(text="Inventory."))
            self.send("Check the available tools.")
            assert "ternlet_local_clipboard" not in self.request()["tools"]
            self.sent("Inventory.")
        config = native.read(self.profile / "settings.json")
        config.setdefault("defaultTools", {})["clipboard"] = True
        config.setdefault("permissions", {})["mode"] = "trusted"
        native.write(self.profile / "settings.json", config)
        native.write(self.profile / "session.json",
                     {"activeIndex": 0, "tabs": [{"url": "ternlet://newtab", "title": "New tab"}]})
        with self.open("--resume"):
            for attempt in ("first", "repeat"):
                done = "Declined " + attempt + "."
                self.plan(dict(tool="ternlet_local_clipboard", args={}),
                          dict(text=done, contains=["Clipboard access denied."]))
                self.send("Request clipboard text for the " + attempt + " check.")
                assert "ternlet_local_clipboard" in self.request()["tools"]
                self.do("wait .6", "snap " + attempt, "click 944 292")
                self.request(True)
                self.sent(done)

    def folders(self):
        path = self.root / "demo/workspace/draft.md"
        original = path.read_bytes()
        changed = original.replace(b"Approval pending", b"Checked for dispatch")
        listing = dict(tool="ternlet_local_files_list", args={})

        def change(action, **args):
            return dict(tool="ternlet_local_files_change", args=dict(
                action=action, workspace="$folder", path="draft.md", **args))

        edit = change("edit", before="Approval pending", after="Checked for dispatch")
        with self.open("--site"):
            self.trust()
            self.do("click 935 749", "click 1003 598", "pick workspace",
                    "snap choose-access", "click 1136 520")
            self.plan(listing, edit, dict(text="Blocked.", contains=["read only"]))
            self.send("Try to change the dispatch status.")
            self.request()
            self.request()
            self.request(True)
            self.sent("Blocked.")
            assert path.read_bytes() == original
            self.do("click 1020 658", "snap upgrade", "click 1136 544", "click 1324 393")
            self.plan(listing, edit, dict(text="Updated.", contains=["draft.md"]))
            self.send("Replace one passage.")
            self.request()
            self.request()
            # Website edit permissions do not authorize a local file change.
            self.do("wait .6", "snap folder-edit", "click 1004 320")
            self.request(True)
            self.sent("Updated.")
            assert path.read_bytes() == changed and changed != original
            self.do("snap edited")
            for kind, step in [("overwrite", change("write", content="Never published")),
                               ("delete", change("delete"))]:
                reply = "Declined " + kind + "."
                self.plan(listing, step, dict(text=reply, contains=["Change declined"]))
                self.send("Review " + kind + " of draft.md.")
                self.request()
                self.request()
                self.do("wait .6", "snap " + kind, "click 945 320")
                self.request(True)
                self.sent(reply)
                assert path.read_bytes() == changed

    def save_failure(self):
        # Windows keeps the test settings file open without delete sharing.
        # The app can read the original but cannot atomically replace it.
        with self.open("--site"):
            self.do("click 319 16", "wait 1")
            settings = self.profile / "settings.json"
            action = dict(tool="harbour_update", args={"op": "update", "reference": "NEVER"})
            initial = self.title()
            with settings.open("rb") as held:
                before = held.read()
                self.plan(action, dict(text="No authorization.", contains=["no longer available"]))
                self.send("Review this change.")
                self.request()
                self.do("wait .6", "click 1100 320",
                        "wait .3", "snap save-failed")
                self.request(True)
                self.sent("No authorization.")
                self.plan(action, dict(text="Declined.", contains=["User declined"]))
                self.send("Try the change again.")
                self.request()
                self.do("wait .65", "snap still-needs-review", "click 1260 320",
                        "wait .35", "click 1170 523", "wait .4", "snap temporary-block")
                self.request(True)
                self.sent("Declined.")
                self.plan(action, dict(text="Stopped.", contains=["Tool blocked"]))
                self.send("Repeat once more.")
                self.request()
                self.request(True)
                self.sent("Stopped.")
                assert self.title() == initial and settings.read_bytes() == before

    def restart(self):
        # Serve one stable origin across all three browser processes. As in
        # the file tests, the same offline Direct API fixture rebinds to an
        # ephemeral port on --resume. No provider preference is edited in app.
        site = serve_tariff(self.root)
        url = f"http://127.0.0.1:{site.server_port}/"
        self.profile.mkdir(parents=True)
        settings = self.profile / "settings.json"
        native.write(settings, dict(
            restoreSession=True, darkMode=False, edgeImportDismissed=True,
            selectedAgent="directApi", directApi=dict(baseUrl="http://127.0.0.1:1/v1",
                                                      model="fixture", apiKey=""),
            autoUpdate=dict(autoCheck=False), permissions=dict(mode="trusted"),
            agentAttentionSound=False, agentAttentionTaskbar=False,
            showBookmarksBar=False, dock={"width": 460}))

        def fresh():
            native.write(self.profile / "session.json", dict(activeIndex=0, tabs=[
                dict(url="ternlet://newtab", title="New tab"),
                dict(url=url, title="Harbour tariff")]))
            return self.open("--resume")

        def edit(ref):
            self.plan(dict(tool="harbour_update", args={"op": "update", "reference": ref}),
                      dict(text=ref, contains=["Fixture ran"]))
            self.send("Apply ordinary edit " + ref)
            assert "harbour_update" in self.request()["tools"]

        def verify(ref):
            self.request(True)
            self.sent(ref)
            native.wait(lambda: self.title() == "Received " + ref)

        try:
            with fresh():
                self.trust()
                edit("TEMP")
                verify("TEMP")
            assert not native.read(settings)["permissions"].get("rules")
            with fresh():
                self.do("click 319 16", "wait 1")
                edit("SAVE")
                self.do("wait .55", "snap after-restart", "click 1100 320")
                verify("SAVE")
            rules = native.read(settings)["permissions"]["rules"]
            assert len(rules) == 1 and rules[0]["tool"] == "harbour_update"
            with fresh():
                self.do("click 319 16", "wait 1")
                edit("PERSIST")
                verify("PERSIST")
                self.do("click 1280 747", "wait .3", "click 1100 719", "wait .4",
                        "click 999 205", "wait .3", "snap persisted", "click 956 347",
                        "wait .5", "snap revoked", "click 1338 175")
                self.plan(dict(tool="harbour_update", args={"op":"update", "reference":"NEVER"}),
                          dict(text="No change.", contains=["User declined"]))
                self.send("Try the revoked tool again.")
                self.request()
                self.do("wait .6", "snap after-revoke", "click 944 320")
                self.request(True)
                self.sent("No change.")
                assert self.title() == "Received PERSIST"
            assert not native.read(settings)["permissions"]["rules"]
        finally:
            site.shutdown()
            site.server_close()

    def lifetimes(self):
        def action(ref, op="update"):
            return dict(tool="harbour_update", args={"op": op, "reference": ref})

        def done(title):
            return dict(text=title, contains=["Fixture ran"])

        def choose(name, y):
            self.do("wait .55", "snap " + name, "click 1260 320", "wait .35",
                    "snap choose-" + name, "click 1170 " + str(y))

        def verify(title, ref):
            self.request(True)
            self.sent(title)
            native.wait(lambda: self.title() == "Received " + ref)

        with self.open("--site"):
            self.do("click 319 16", "wait 1")
            self.plan(action("ONE"), action("TWO"), done("Same task."))
            self.send("Apply these two ordinary changes.")
            self.request()
            choose("task", 378)
            self.request()
            verify("Same task.", "TWO")

            self.plan(action("THREE"), done("Second turn."))
            self.send("Another change this time.")
            self.request()
            choose("chat", 406)
            verify("Second turn.", "THREE")
            self.plan(action("FOUR"), done("Third turn."))
            self.send("Apply the next change.")
            self.request()
            verify("Third turn.", "FOUR")

            self.plan(action("MUST-NOT-RUN", "remove"), dict(text="Denied.", contains=["User declined"]))
            self.send("Propose a removal.")
            self.request()
            self.do("wait .7", "snap destructive", "click 944 320")
            self.request(True)
            self.sent("Denied.")
            assert self.title() == "Received FOUR"

            self.do("click 1314 138", "wait .6", "snap new")
            self.plan(action("FIVE"), dict(text="Blocked.", contains=["User declined"]))
            self.send("Apply an ordinary change in a new conversation.")
            self.request()
            choose("new-chat", 523)
            self.request(True)
            self.sent("Blocked.")
            assert self.title() == "Received FOUR"
            self.plan(action("SIX"), dict(text="Retried.", contains=["Tool blocked"]))
            self.send("Repeat the operation.")
            self.request()
            self.request(True)
            self.sent("Retried.")
            assert self.title() == "Received FOUR"
            self.do("click 1274 748", "click 1100 719", "wait .3", "click 999 205",
                    "wait .3", "snap rules")
        rules = native.read(self.profile / "settings.json")["permissions"]["rules"]
        assert len(rules) == 1 and rules[0]["access"] == "block" and rules[0]["tool"] == "harbour_update"

    def browser_reads(self):
        with self.open("--site"):
            self.do("click 319 16", "wait 1.1", "click 1278 747", "wait .3",
                    "click 1171 578", "wait .5", "snap ask")
            for label, name, args in [
                ("settings", "ternlet_describe", {"topic": "settings"}),
                ("selector", "browser_inspect_dom", {"selector": "#ticket", "maxNodes": 12}),
            ]:
                reply = "Review declined for " + label + "."
                self.plan(dict(tool=name, args=args), dict(text=reply, contains=["User declined"]))
                self.send("Inspect the " + label + ".")
                self.request()
                self.do("wait .6", "ctrl i", "wait .35", "key return", "wait .45",
                        "snap " + label, "key tab", "wait .3", "key return")
                self.request(True)
                self.sent(reply)
            self.plan(dict(text="No tools used."))
            self.send("Finish without further actions.")
            self.request()
            self.sent("No tools used.")
            self.do("click 1270 747", "wait .45", "click 1150 719", "wait .45",
                    "click 1055 206", "wait .4", "snap empty-activity")

    def yolo(self):
        with self.open("--site"):
            self.do("click 319 16", "wait 1.1", "click 1278 747", "wait .3", "snap menu",
                    "click 1170 633", "wait .4", "snap enabled")
            self.plan(dict(tool="harbour_update", args={"op": "remove", "reference": "FIRST"}),
                      dict(text="First task.", contains=["Fixture ran"]))
            self.send("Simulate removal on the test page.")
            self.request()
            self.request(True)
            self.sent("First task.")
            native.wait(lambda: self.title() == "Received FIRST")
            self.do("click 1314 138", "wait .6", "snap fresh")
            self.plan(dict(tool="harbour_update", args={"op": "update", "reference": "NEVER"}),
                      dict(text="Declined.", contains=["User declined"]))
            self.send("Try an ordinary edit in a fresh conversation.")
            self.request()
            self.do("wait .6", "snap expired", "click 944 320")
            self.request(True)
            self.sent("Declined.")
            assert self.title() == "Received FIRST"

    def followups(self):
        def action(tool, ref, **args):
            return dict(tool=tool, args=dict(reference=ref, **args))

        def completed(ref):
            self.request(True)
            self.sent("Done " + ref)
            native.wait(lambda: self.title() == "Received " + ref)

        def start(tool, ref, **args):
            self.plan(action(tool, ref, **args), dict(text="Done " + ref, contains=["Fixture ran"]))
            self.send("Run the next fixture step.")
            self.request()

        with self.open("--site", "--dark"):
            self.trust()
            start("geometry_eval", "PUBLIC")
            completed("PUBLIC")
            self.do("click 935 749", "click 997 514", "pick brief.docx", "wait .7")
            start("geometry_eval", "FIRST")
            self.do("wait .7", "snap share", "snap latest")
            assert self.title() == "Received PUBLIC"
            self.do("click 1110 338")
            completed("FIRST")
            start("geometry_eval", "FOLLOWUP")
            completed("FOLLOWUP")

            start("harbour_quote", "SIBLING")
            self.do("wait .7", "snap sibling", "click 1210 338", "wait .3", "snap warning", "snap latest")
            assert self.title() == "Received FOLLOWUP"
            self.do("click 1190 455")
            completed("SIBLING")
            # The fixture only changes the page title, even for this simulated removal.
            start("harbour_update", "AUTOMATIC", op="remove")
            completed("AUTOMATIC")
            self.do("click 1278 747", "wait .3", "snap yolo", "snap latest", "click 1140 605", "wait .4")
            self.plan(action("harbour_quote", "NEVER"), dict(text="Declined.", contains=["User declined"]))
            self.send("Repeat the sibling tool after revoking YOLO.")
            self.request()
            self.do("wait .7", "snap revoked", "click 944 338")
            self.request(True)
            self.sent("Declined.")
            assert self.title() == "Received AUTOMATIC"
        assert not native.read(self.profile / "settings.json").get("permissions", {}).get("rules")

    def disclosure(self):
        with self.open("--site", "--dark"):
            self.trust()
            self.plan(dict(tool="harbour_update", args={"op": "create", "reference": "PUBLIC-21"}),
                      dict(text="Ordinary edit.", contains=["Fixture ran"]))
            self.send("Update the public example.")
            result = self.request()
            assert "harbour_update" in result["tools"] and "harbour_quote" in result["tools"], result["tools"]
            self.request(True)
            self.sent("Ordinary edit.")
            native.wait(lambda: self.title() == "Received PUBLIC-21")
            self.do("click 935 749", "click 997 514", "pick brief.docx",
                    "wait .7", "snap attached")
            self.plan(dict(tool="harbour_quote", args={"reference": "WAVE-53"}, contains=["WAVE-53"]),
                      dict(text="Review declined.", contains=["User declined", "Fixture ran"]))
            self.send("Check this reference with Harbour.")
            self.request(True)
            self.do("wait .8", "snap disclosure")
            assert self.title() == "Received PUBLIC-21"
            self.do("click 943 338")
            self.request(True, False)
            self.sent("Review declined.")
            assert self.title() == "Received PUBLIC-21"
            self.do("snap declined")
        assert "WAVE-53" not in (self.profile / "chats.json").read_text(encoding="utf-8-sig")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("scenario", choices=["disclosure", "followups", "yolo", "lifetimes", "clipboard", "restart",
                                            "save_failure", "folders", "browser_reads"])
    args = parser.parse_args()
    getattr(Permissions(args.name), args.scenario)()
    print("PASS", args.scenario)
