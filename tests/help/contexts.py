"""F1 and InPrivate paths in the Windows build using test-owned windows only."""
import argparse
import time
import uuid

from native import ALIAS, ORIGIN, Client, Handbook, native


def inspect(w, profile):
    def open_guide(page):
        w.key("f1")
        w.ready(page, "article")
        state = native.read(profile / "session.json")
        assert state["tabs"][state["activeIndex"]]["url"] == ALIAS + "/" + page

    click = w.point_click
    w.size(1400, 835)
    w.ready(native.CANVAS, "#home")
    click(330, 17)
    time.sleep(.8)
    open_guide("canvas")
    print("Verified F1 in Canvas.", flush=True)
    click(130, 17)
    time.sleep(.5)
    click(1381, 128)
    time.sleep(.8)
    w.shot("provider-settings")
    open_guide("agents/setup")
    print("Verified F1 in provider settings.", flush=True)

    for page, section in (("agents/permissions", None), ("agents/trust", 1039), ("agents/reviews", 1097)):
        click(120, 17)
        time.sleep(.6)
        click(1290, 737)
        time.sleep(.5)
        click(1230, 702)
        time.sleep(.7)
        if section:
            click(section, 236)
            time.sleep(.5)
        w.shot("panel-" + page.split("/")[-1])
        open_guide(page)
        print("Verified F1 for " + page, flush=True)

    note = w.root / "sample.txt"
    note.write_text("A local example for the handbook.", encoding="utf-8")
    click(112, 17)
    time.sleep(.6)
    click(260, 54)
    time.sleep(.5)
    w.type(str(note))
    w.key("return")
    time.sleep(2)
    w.shot("document")
    open_guide("browser/local-files")
    print("Verified F1 in a local document.", flush=True)

    # Switch away from the local file. The extension manager on Canvas
    # should take precedence over the underlying page for F1.
    click(240, 17)
    time.sleep(.7)
    click(1188, 54)  # Extensions
    time.sleep(.8)
    w.shot("extensions")
    open_guide("extensions")
    print("Verified F1 in the extension manager.", flush=True)

    click(1086, 54)  # Command Palette
    time.sleep(.6)
    w.type("New InPrivate Tab")
    time.sleep(.6)
    w.key("return")
    time.sleep(1)
    w.shot("private-start")
    click(1058, 54)  # Help
    w.ready("", ".hero")
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        p.click("#ask-open")
        p.wait("document.querySelector('#disclosure').textContent.includes('InPrivate')")
        assert p.eval("document.querySelector('#ask button[type=submit]').disabled")
        w.shot("private-ask")
        p.click("#ask .dismiss")
        p.click("#query")
        p.input("settings")
        p.wait("!!document.querySelector('#results a')")
    assert all(t["url"] != ALIAS for t in native.read(profile / "session.json")["tabs"])
    print("Verified offline search, disabled Ask and no saved private Help tab.", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", choices=["debug", "release"], default="debug")
    args = parser.parse_args()
    name = "contexts-" + uuid.uuid4().hex[:8]
    root = native.folder(name)
    native.prepare(name, "empty")
    print(root, flush=True)
    profile = native.profile(root)
    settings = native.read(profile / "settings.json")
    native.write(profile / "settings.json", dict(settings, showBookmarksBar=True))
    native.write(root / "fixture.json", dict(sites=[ORIGIN]))
    w = Handbook.launch(name, args.build)
    try:
        try:
            inspect(w, profile)
        except Exception:
            w.shot("context-failure")
            raise
    finally:
        w.close()


if __name__ == "__main__":
    main()
