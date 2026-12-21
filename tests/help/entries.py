"""Check native Help entry points and reproduce the handbook screenshots.

Run after building the Windows browser. Every input targets the disposable
process owned by this test. Only built-in pages and sample data are used.
"""
import argparse
import time
import uuid

from native import ALIAS, ORIGIN, Client, Handbook, native


def prepare():
    name = "entries-" + uuid.uuid4().hex[:8]
    root = native.folder(name)
    native.prepare(name, "empty")
    profile = native.profile(root)
    print(root, flush=True)
    items = [
        ("Ternlet Help", ALIAS, ""),
        ("The island line", native.CANVAS, "Projects"),
        ("WebMCP Playground", "ternlet://playground", "Projects"),
        ("Keyboard shortcuts", ALIAS + "/shortcuts", "Guides"),
        ("Moving from Edge", ALIAS + "/getting-started/edge", "Guides"),
        ("Local files", ALIAS + "/browser/local-files", "Guides"),
        ("Agent permissions", ALIAS + "/agents/permissions", "Guides"),
    ]
    saved = native.read(profile / "settings.json")
    saved.update(selectedAgent="openAiCodex", showBookmarksBar=True, bookmarks=[
        dict(id=str(i), title=title, folder=folder, onBar=i < 4, url=url)
        for i, (title, url, folder) in enumerate(items)
    ])
    native.write(profile / "settings.json", saved)
    native.write(root / "fixture.json", dict(sites=[ORIGIN]))
    native.write(profile / "session.json", dict(activeIndex=0, tabs=[
        dict(url=url, title=title) for url, title in [
            ("ternlet://newtab", "New Tab"), (native.CANVAS, "Ternlet Canvas"),
            ("ternlet://favorites", "Favorites"), ("ternlet://playground", "Playground")
        ]
    ]))
    return name, profile


def check_entries(w, profile):
    def active():
        state = native.read(profile / "session.json")
        return state["tabs"][state["activeIndex"]]["url"]

    def expect(url):
        try:
            native.wait(lambda: active() == url, 15)
        except Exception:
            w.shot("entry-failure")
            raise AssertionError(f"Expected {url}, got {active()}") from None

    def capture(name):
        time.sleep(1)
        w.shot(name)

    w.size(1400, 835)
    time.sleep(2)
    click = w.point_click
    capture("welcome")
    click(1290, 737)
    capture("shield")
    w.key("escape")
    click(468, 297)
    expect(ALIAS)
    w.ready("", ".hero")
    capture("welcome-entry")
    click(330, 17)
    expect(native.CANVAS)
    time.sleep(.8)
    click(1376, 54)
    capture("canvas-wide")
    click(540, 17)
    expect("ternlet://favorites")
    capture("favorites")
    click(757, 17)
    expect("ternlet://playground")
    time.sleep(.8)
    click(1376, 54)
    click(1132, 54)  # Page tools
    capture("tools")
    w.key("f1")
    expect(ALIAS + "/webmcp/page-tools")
    w.ready("webmcp/page-tools", "article")
    capture("context")
    # Open the same command palette as Ctrl+K. A bookmark matches first.
    click(1086, 54)  # Command Palette
    time.sleep(.5)
    w.type("permissions")
    capture("palette")
    w.key("down")
    w.key("return")
    expect(ALIAS + "/agents/permissions")
    w.ready("agents/permissions", "article")
    capture("permissions")
    click(1058, 54)  # Help
    expect(ALIAS)
    capture("toolbar")
    # Save the current guide through the star, then reopen a different
    # built-in guide from the actual Favorites manager.
    w.key("f1")
    expect(ALIAS + "/webmcp/page-tools")
    click(999, 54)  # Save the guide
    time.sleep(.7)
    w.shot("saved")
    native.wait(lambda: native.read(profile / "settings.json")["bookmarks"][-1]["url"]
                == ALIAS + "/webmcp/page-tools")
    w.key("escape")
    click(390, 17)  # Third tab after seven tabs have been opened.
    expect("ternlet://favorites")
    time.sleep(1)
    # Only the test process's own loopback Favorites origin is eligible.
    w.verify(w.hwnd)
    pages = [f"http://127.0.0.1:{item.laddr.port}/favorites"
             for item in w.process.net_connections("tcp")
             if item.status == "LISTEN" and item.laddr.ip == "127.0.0.1"]
    native.write(w.root / "fixture.json", dict(sites=[ORIGIN, *pages]))
    for url in pages:
        try:
            ws = w._fixture_page(url)
        except ValueError:
            continue
        with ws:
            client = Client(ws)
            selector = 'a.open[href="ternlet://help/shortcuts"]'
            client.wait("!!document.querySelector('a.open')")
            client.click(selector)
        break
    else:
        raise AssertionError("The test browser did not open its own Favorites page")
    expect(ALIAS + "/shortcuts")
    w.ready("shortcuts", "article")
    capture("reopened")
    print("Verified Welcome, Page tools F1, palette, toolbar and Help Favorites.", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", choices=["debug", "release"], default="debug")
    args = parser.parse_args()
    name, profile = prepare()
    w = Handbook.launch(name, args.build)
    try:
        check_entries(w, profile)
    finally:
        w.close()
    w = Handbook.launch(name, args.build)
    try:
        w.size(1400, 835)
        w.ready("shortcuts", "article")
        w.shot("restart")
        assert any(b["url"] == ALIAS + "/webmcp/page-tools"
                   for b in native.read(profile / "settings.json")["bookmarks"])
        print("Verified restored Favorites and active guide.", flush=True)
    finally:
        w.close()


if __name__ == "__main__":
    main()
