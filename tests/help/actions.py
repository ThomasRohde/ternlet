"""Exercise the installed navigation actions with actual user events."""
import argparse
import time
import uuid

from native import ALIAS, ORIGIN, Client, Handbook, native


def inspect(w, profile):
    def active():
        state = native.read(profile / "session.json")
        return state["tabs"][state["activeIndex"]]["url"]

    w.size(1450, 870)
    w.ready("", ".hero")
    page = ""
    for slug, action, destination in [
        ("browser/history", "settings", ALIAS + "/browser/settings"),
        ("browser/command-palette", "command-palette", None),
        ("browser/downloads", "downloads", None),
        ("agents/parallel-agents", "agents", None),
        ("browser/favorites", "favorites", "ternlet://favorites"),
        ("webmcp", "playground", "ternlet://playground"),
        ("browser/tabs", "new-tab", "ternlet://newtab"),
        ("canvas/first-canvas", "canvas", native.CANVAS),
    ]:
        with w._fixture_page(ORIGIN + page) as ws:
            Client(ws).send("Page.navigate", url=ORIGIN + slug)
        page = slug
        w.ready(page, "button.action")
        native.wait(lambda: active() == ALIAS + "/" + page)
        with w._fixture_page(ORIGIN + page) as ws:
            p = Client(ws)
            # Programmatic clicks must be inert. Send real input separately.
            p.eval("document.querySelector('button.action').click()")
            time.sleep(.25)
            assert active() == ALIAS + "/" + page
            p.click("button.action")
        time.sleep(1.2)
        w.shot(action)
        if action in ("settings", "downloads", "agents", "command-palette"):
            # F1 returns to the opener's guide or the Settings guide. An
            # unopened surface would land at Help home and fail the test.
            w.key("f1")
            native.wait(lambda: active() == (destination or ALIAS + "/" + page))
            time.sleep(.7)
        if destination:
            native.wait(lambda: active() == destination)
            w.point_click(100, 17)
            native.wait(lambda: active() == ALIAS + "/" + page)
        else:
            assert active() == ALIAS + "/" + page
        print("Checked " + action, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", choices=["debug", "release"], default="debug")
    args = parser.parse_args()
    name = "actions-" + uuid.uuid4().hex[:8]
    root = native.folder(name)
    native.prepare(name, "empty")
    print(root, flush=True)
    profile = native.profile(root)
    native.write(root / "fixture.json", dict(sites=[ORIGIN]))
    native.write(profile / "session.json", dict(
        activeIndex=0, tabs=[dict(url=ALIAS, title="Ternlet Help")]))
    w = Handbook.launch(name, args.build)
    try:
        try:
            inspect(w, profile)
        except Exception:
            w.shot("action-failure")
            raise
    finally:
        w.close()


if __name__ == "__main__":
    main()
