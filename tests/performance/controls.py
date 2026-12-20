"""Functional input and control paths, timed separately from continuous typing."""

import json
from time import perf_counter_ns as now, sleep

from native import native, wc, win32api, gui


def stroke(ui, key):
    """Send only to the window owned by the synthetic profile."""
    code = (win32api.MapVirtualKey(key, 0) << 16) | 1
    ui.post(wc.WM_KEYDOWN, key, code)
    ui.post(wc.WM_KEYUP, key, code | 0xC0000000)


def tap(ui, x, y):
    p = ui.point(*ui.xy(x, y))
    ui.post(wc.WM_MOUSEMOVE, 0, p)
    ui.post(wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, p)
    ui.post(wc.WM_LBUTTONUP, 0, p)


def edits(run):
    """Nontrivial editing. End each operation with a known caret."""
    ui = run.ui
    ui.type("plane")
    stroke(ui, wc.VK_LEFT)
    stroke(ui, wc.VK_BACK)
    ui.post(wc.WM_CHAR, ord("t"), 1)
    stroke(ui, wc.VK_END)
    for c in " CAD":
        ui.post(wc.WM_CHAR, ord(c), 1)
    run.drafts[0] = "plate CAD"
    sleep(0.15)
    # Select the complete single-line draft from the end toward its start.
    ui.drag(*ui.xy(1160, 685), *ui.xy(916, 685))
    ui.type("Revised front fork.")
    run.drafts[0] = "Revised front fork."
    if run.args.paste:
        paragraph = " Check the bearings under load. Keep the chain aligned and measure again."
        ui.activate()
        ui.paste("text", paragraph)
        run.drafts[0] += paragraph


def scroll(ui):
    p = ui.xy(1110, 452)
    ui.move(*p)
    screen = win32api.MAKELONG(*gui.ClientToScreen(ui.hwnd, p))
    sleep(0.08)
    for direction in (1, -1):
        for _ in range(12):
            ui.post(wc.WM_MOUSEWHEEL, win32api.MAKELONG(0, 120 * direction & 0xFFFF), screen)
            sleep(0.032)
        sleep(0.2)


def website(run):
    """Request input on the fixture page and verify its own event witnesses."""
    ui = run.ui
    page = run.tabs[0]["url"]
    native.write(run.folder / "fixture.json", dict(sites=[page]))
    with ui._fixture_page(page) as ws:

        def dispatch(i, **opts):
            ws.send(json.dumps(dict(id=i, method="Input.dispatchMouseEvent", params=opts)))
            while True:
                result = json.loads(ws.recv(timeout=4))
                if result.get("id") == i:
                    assert "error" not in result, result
                    return

        a = now()
        dispatch(1, type="mousePressed", x=100, y=38, button="left", clickCount=1)
        dispatch(2, type="mouseReleased", x=100, y=38, button="left", clickCount=1)
        native.wait(lambda: run.fixture.state(0)["clicks"] > 0)
        run.windows["page_click"] = (a, run.fixture.state(0)["clicks_ns"])
        a = now()
        for i in range(8):
            dispatch(i + 3, type="mouseWheel", x=260, y=300, deltaX=0, deltaY=120)
            sleep(0.028)
        native.wait(lambda: run.fixture.state(0)["scrolled"] > 0)
        run.windows["page_scroll"] = (a, run.fixture.state(0)["scrolled_ns"])


def browser_controls(run):
    ui = run.ui
    run.click(505, 54)
    t = now()
    for char in "lightweight address bar search":
        ui.post(wc.WM_CHAR, ord(char), 1)
        sleep(0.055)
    run.windows["address"] = (t, now())
    ui.key("escape")
    if run.args.snap:
        ui.snap("hidden")
    t = now()
    for button, label in [(1130, "tab_search"), (1195, "profiles")]:
        t = now()
        run.click(button, 16)
        if run.args.snap:
            ui.snap(label)
        ui.key("escape")
        run.windows[label] = (t, now())
    t = now()
    run.click(482 if len(run.tabs) == 2 else 699, 16)
    native.wait(lambda: len(native.read(run.profile / "session.json")["tabs"]) == len(run.tabs) + 1, 3)
    run.windows["new_tab"] = (t, now())


def settle(run):
    """Keep the conversation, drawer, typing rate and remaining draft in place."""
    from viewport import switch_back

    ui = run.ui
    run.prompt(0, run.fixture.prompts[0])
    run.wait_started()
    run.type_for("active", 4000, True)
    state = run.snapshot()
    assert state["phase"] == "complete" and state["verified"] == run.args.calls
    sleep(0.85)
    run.type_for("after", run.args.keys)
    start = run.windows["after"][1]
    assert gui.GetForegroundWindow() == ui.hwnd
    sleep(max(0, 30 - (now() - start) / 1e9))
    for a, b in ((0, 2), (2, 10), (10, 30)):
        run.windows[f"idle_{a}_{b}"] = (start + a * 10**9, start + b * 10**9)
    assert gui.GetForegroundWindow() == ui.hwnd
    run.type_for("elapsed", run.args.keys)
    switch_back(ui)
    run.type_for("refocus", run.args.keys)


def passage_change(run, first, last, bottom=544):
    """Compare only transcript pixels, excluding scrollbars, controls and composer."""
    from PIL import Image, ImageChops, ImageStat

    def body(name):
        with Image.open(run.folder / (name + ".png")) as shot:
            return shot.crop((*run.ui.xy(935, 180), *run.ui.xy(1280, bottom))).convert("RGB")

    return max(ImageStat.Stat(ImageChops.difference(body(first), body(last))).mean)


def exercise(run):
    ui = run.ui
    case = run.args.case
    if case == "settle":
        return settle(run)
    if case == "browser":
        run.click(1336, 54)
        t = now()
        sleep(max(run.args.idle, 2))
        run.windows["hidden"] = (t, now())
        website(run)
        t = now()
        for _ in range(6):
            run.tab(1)
            run.tab(0)
        run.windows["tabs"] = (t, now())
        browser_controls(run)
        return

    run.prompt(0, run.server and __import__("studio").PROMPT or run.fixture.prompts[0])
    native.wait(lambda: run.snapshot()["started_ns"] is not None, 12)
    start = run.snapshot()["started_ns"]
    if case == "stop":
        sleep(run.args.hold)
        pressed = now()
        run.windows["waiting"] = (start, pressed)
        tap(ui, 1323, 484 if run.drawer else 748)
        native.wait(lambda: run.fixture.state(0)["phase"] == "cancelled", 5)
        run.windows["cancel"] = (pressed, run.fixture.state(0)["finished_ns"])
        sleep(0.6)
        run.prompt(0, run.fixture.resume(0))
        native.wait(lambda: run.fixture.state(0)["phase"] == "complete", 8)
        run.windows["restart"] = (pressed, run.fixture.state(0)["finished_ns"])
        return
    if case == "reading":
        native.wait(lambda: run.fixture.state(0)["verified"] >= 1300, 18)
        ui.snap("following")
        for _ in range(7):
            ui.command("wheel 1090 401 3")
        ui.snap("back")
        sleep(0.45)
        ui.snap("reading")
        # Scroll both ways inside the same growing answer. Both the text
        # and the transcript can receive a wheel event. It must move once.
        for _ in range(3):
            ui.command("wheel 1090 401 3")
        ui.snap("earlier")
        for _ in range(3):
            ui.command("wheel 1090 401 -3")
        ui.snap("same")
        run.tab(1)
        sleep(0.45)
        ui.snap("sparse")
        run.tab(0)
        sleep(0.8)
        ui.snap("returned")
        for _ in range(9):
            ui.command("wheel 1090 401 -3")
        ui.snap("resumed")
        native.wait(lambda: run.snapshot()["phase"] == "complete", 40)
        sleep(0.4)
        ui.drag(*ui.xy(954, 320), *ui.xy(1154, 439))
        ui.snap("selection")
        # The scroller's return-to-end button must reveal the final code
        # block and footer even after a selection in the middle of a reply.
        run.click(1130, 620)
        sleep(0.7)
        ui.snap("end")
        if run.args.version == "candidate":
            assert passage_change(run, "following", "reading") > 1, "The transcript did not scroll"
            assert passage_change(run, "reading", "earlier") > 1, "Wheel did not move within the reply"
            assert passage_change(run, "reading", "same") < 1, "Wheel movements did not cancel out"
            assert passage_change(run, "reading", "returned") < 1, "Tab switch moved the reading anchor"
            assert passage_change(run, "selection", "end") > 1, "Could not return to the last response"
    elif case == "review":
        sleep(0.7)
        if run.args.snap:
            ui.snap("review")
        for i in range(run.args.calls):
            native.wait(lambda: run.fixture.state(0)["verified"] >= i, 6)
            sleep(0.32)
            tap(ui, 960 if run.legacy else 1025, 232 if run.legacy else 320)
        native.wait(lambda: run.snapshot()["phase"] == "complete", 6)
    else:
        edits(run)
        if run.args.snap:
            ui.snap("edited")
        t = now()
        if not run.legacy:
            run.click(1270, 748)
            if run.args.snap:
                ui.snap("permissions")
            ui.key("escape")
            run.windows["menu"] = (t, now())
        t = now()
        scroll(ui)
        run.windows["scroll"] = (t, now())
        if case == "studio-controls":
            # Return to the tail and inspect a live operation.
            run.click(1032, 587)
            if run.args.snap:
                ui.snap("card")
            sleep(0.2)
            run.click(1032, 587)
        t = now()
        for _ in range(2 if run.server else 5):
            run.tab(1)
            run.tab(0)
        run.windows["tabs"] = (t, now())
        if not run.server:
            t = now()
            run.click(1260, 54)
            if run.args.snap:
                ui.snap("agents")
            ui.key("escape")
            run.windows["overview"] = (t, now())
            t = now()
            ui.drag(*ui.xy(900, 480), *ui.xy(790, 480))
            if run.args.snap:
                ui.snap("wide")
            ui.drag(*ui.xy(790, 480), *ui.xy(900, 480))
            run.windows["resize"] = (t, now())
            run.toggle()
            run.toggle()
            t = now()
            for mode in (True, False):
                run.click(1240, 16)
                native.wait(lambda: native.read(run.profile / "settings.json")["darkMode"] == mode, 4)
                if mode and run.args.snap:
                    ui.snap("dark")
            run.windows["theme"] = (t, now())
            website(run)
            browser_controls(run)
        native.wait(lambda: run.snapshot()["phase"] != "running", 60)
        assert run.snapshot()["phase"] == "complete", run.snapshot()["phase"]
    run.windows["active"] = (start, run.snapshot()["finished_ns"])
    if case in ("controls", "studio-controls"):
        latest = run.windows["active"][1]
        for label, (a, b) in tuple(run.windows.items()):
            if label != "idle" and a != start:
                # Timed controls must actually intersect the agent's work.
                if a >= latest:
                    raise RuntimeError(f"No active {label} measurement")
                run.windows[label] = (max(a, start), min(b, latest))
    sleep(1.0)
