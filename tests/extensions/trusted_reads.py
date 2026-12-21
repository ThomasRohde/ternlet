"""Check one native grant, two story IDs, restart and revocation without a provider."""
import argparse
import time
import uuid

from acceptance import Session, options
from desktop import launch, native
from frames import Frames

NAME = "Story Reader"


def prepare(profile, origin, article=False):
    # Start with a disconnected draft and two existing saved scripts. No
    # installation, access decisions, stored data or user profiles are copied.
    def script(name, schema, code):
        return dict(name=name, description="Read sample stories", inputSchema=schema,
                    annotations=dict(readOnlyHint=True, destructiveHint=False), code=code)

    schema = dict(type="object", required=["id"], properties=dict(
        id=dict(type="string"), page=dict(type="integer", minimum=1, maximum=50),
        filter=dict(type="string")))
    tools = [
        script("list_stories", dict(type="object", properties={}), "return ['11','22'];"),
        script("get_item", schema, "return 'Discussion ' + args.id;"),
    ]
    if article:
        tools.append(script("read_article", dict(type="object", required=["id"],
            properties=dict(id=dict(type="string", pattern="^[0-9]+$"))),
            "return 'Article ' + args.id;"))
    stamp = "2026-12-21T07:00:00Z"
    folder = profile/"tools"/"sites"
    folder.mkdir(parents=True)
    native.write(folder/"reader.json", dict(origin=origin, pathPrefix="/homes",
        mode="useCustom", preferCustom=True, createdBy="Fixture", createdAt=stamp,
        updatedAt=stamp, tools=tools))
    package = dict(sdk=1, manifest=dict(name=NAME, description="Read stories and discussions.",
        scope=origin+"/homes", permissions=["storage"],
        tools=[dict(name=t["name"], custom=True) for t in tools]), files=dict(
        html='<button id="load">Load stories</button><button>First</button><button>Second</button>'
             '<button>Filter</button><p>Choose Load stories.</p>',
        css='button{margin:10px;width:120px;height:40px}p{padding:16px}',
        js="""
const [load, first, second, filter] = document.querySelectorAll('button')
let ids = []
async function show(value) {
  document.querySelector('p').textContent = String(value)
  const log = await ternlet.storage.get('log') || []
  await ternlet.storage.set('log', log.concat(String(value)))
}
load.onclick = async () => show(ids = await ternlet.site.callTool('list_stories', {}))
const read = async args => show(await ternlet.site.callTool('get_item', args))
first.onclick = () => read({id:ids[0], page:1})
second.onclick = () => read({id:ids[1], page:2})
filter.onclick = () => read({id:ids[0], page:1, filter:'fiction'}).catch(error => {
  document.querySelector('p').textContent = error.message
})
"""))
    if article:
        package["files"]["js"] += """
for (const id of ['50988103', '50988104']) {
  const b = document.createElement('button')
  b.textContent = 'Article ' + id
  b.onclick = async () => show(await ternlet.site.callTool('read_article', {id}))
  document.querySelector('p').before(b)
}
"""
    folder = profile/"extensions"
    folder.mkdir()
    key = str(uuid.uuid4())
    native.write(folder/(key+".json"), dict(id=key, revision=1, installed=None,
        draft=dict(revision=1, package=package), history=[], enabled=False, grant=None,
        retained=None, data_version=None))


def log_is(s, *expected):
    native.wait(lambda: s.data(NAME).get("log") == list(expected), 8)


def preference(s):
    return s.library/"preferences"/"reads"/(s.record(NAME)["id"]+".json")


def primary(s, x, low, high, *, click_x=None):
    # Find the native blue action below variable-height text and script source.
    with Frames(s.ui) as frames:
        def find():
            frames.capture()
            rows = [y for y in range(low, high) if frames.near(x, y, (53, 105, 161))]
            if len(rows) >= 8 and rows[-1] - rows[0] <= 26:
                return (rows[0] + rows[-1]) // 2
        y = native.wait(find, 5)
    s.click(click_x or x, y)


def install(ui, server, ms, article=False):
    s = Session(ui)
    s.click(1148, 54)
    time.sleep(.45)
    s.shot("library")
    primary(s, 946, 320, 450)  # Preview
    time.sleep(.8)
    s.click(1236, 97)
    time.sleep(.6)
    ui.command("wheel 1090 689 -96")
    time.sleep(.5)
    s.shot("install")
    primary(s, 1108, 460, 815)  # Keep extension
    native.wait(lambda: s.record(NAME)["installed"], 6)
    time.sleep(.7)
    s.click(1194, 97)
    time.sleep(.6)
    s.click(990, 95)
    native.wait(lambda: (s.library/"preferences"/"site-views.json").exists(), 5)
    assert not preference(s).exists() and not s.data(NAME)
    s.web(54, 145)
    time.sleep(.65)
    s.shot("request")
    s.click(610, 289)
    time.sleep(.65)
    s.shot("review")
    assert not preference(s).exists()
    primary(s, 565, 585, 810)  # Trust & auto-load
    log_is(s, "11,22")
    saved = native.read(preference(s))["trust"]
    assert sorted(saved["tools"]) == ["get_item", "list_stories"] + (["read_article"] if article else [])
    assert saved["on_open"]["enabled"] and saved["on_open"]["tool"] == "list_stories"
    s.web(200, 145)
    log_is(s, "11,22", "Discussion 11")
    s.web(340, 145)
    log_is(s, "11,22", "Discussion 11", "Discussion 22")
    s.shot("second-story")
    assert not server.serial


def articles(ui, server, ms):
    s = Session(ui)
    expected = ["11,22", "Discussion 11", "Discussion 22", "11,22"]
    log_is(s, *expected)
    s.shot("article-start")
    s.web(620, 145)
    time.sleep(.8)
    s.shot("article-review")
    assert s.data(NAME)["log"] == expected
    s.click(610, 398)  # YOLO and run the pending request
    time.sleep(.65)
    s.shot("article-yolo")
    expected.append("Article 50988103")
    log_is(s, *expected)
    s.web(760, 145)
    expected.append("Article 50988104")
    log_is(s, *expected)
    assert "read_article" not in native.read(preference(s))["trust"]["tools"]
    s.click(158, 95)
    time.sleep(.65)
    s.shot("article-levels")
    s.click(55, 162)  # Do not trust
    time.sleep(.5)
    s.click(158, 95)
    time.sleep(.6)
    s.shot("article-ask")
    s.web(200, 145)
    time.sleep(.7)
    s.shot("paused-grant")
    assert s.data(NAME)["log"] == expected
    s.click(544, 417)  # Balanced
    time.sleep(.5)
    s.click(501, 347)  # Allow once
    expected.append("Discussion 11")
    log_is(s, *expected)
    s.web(620, 145)
    time.sleep(.7)
    s.shot("offer-addition")
    s.click(610, 328)  # Always allow…
    time.sleep(.7)
    s.shot("review-addition")
    primary(s, 490, 430, 680)
    expected.append("Article 50988103")
    log_is(s, *expected)
    s.web(760, 145)
    expected.append("Article 50988104")
    log_is(s, *expected)
    saved = native.read(preference(s))["trust"]
    assert sorted(saved["tools"]) == ["get_item", "list_stories", "read_article"]
    assert saved["on_open"]["enabled"] and saved["on_open"]["tool"] == "list_stories"
    assert not server.serial


def resume(ui, server, ms):
    s = Session(ui)
    expected = ["11,22", "Discussion 11", "Discussion 22", "11,22"]
    log_is(s, *expected)
    s.shot("startup")
    s.web(200, 145)
    expected.append("Discussion 11")
    log_is(s, *expected)
    s.web(480, 145)
    time.sleep(.65)
    s.shot("text-review")
    assert s.data(NAME)["log"] == expected
    with Frames(ui) as frames:
        frames.until(lambda f: f.near(475, 368, (53, 105, 161)), "Allow once for a filter")
    s.click(428, 366)
    time.sleep(.5)
    s.click(1308, 96)
    time.sleep(.6)
    s.shot("manage")
    assert s.data(NAME)["log"] == expected
    path = preference(s)
    s.click(1001, 572)
    native.wait(lambda: not native.read(path)["trust"]["on_open"]["enabled"])
    s.click(1250, 100)
    time.sleep(.65)
    s.click(80, 54)
    time.sleep(1.7)
    s.shot("auto-off")
    assert s.data(NAME)["log"] == expected
    s.web(54, 145)
    expected.append("11,22")
    log_is(s, *expected)
    s.click(1308, 96)
    time.sleep(.6)
    s.click(1001, 572)
    native.wait(lambda: native.read(path)["trust"]["on_open"]["enabled"])
    s.click(1130, 572)  # Stop trusting
    native.wait(lambda: not path.exists(), 5)
    assert (s.library/"preferences"/"site-views.json").exists()
    s.click(1250, 100)
    time.sleep(.65)
    s.web(54, 145)
    time.sleep(.65)
    s.shot("ask-again")
    assert s.data(NAME)["log"] == expected
    primary(s, 475, 255, 325)  # Allow once
    expected.append("11,22")
    log_is(s, *expected)
    assert not path.exists()
    s.web(200, 145)
    time.sleep(.65)
    primary(s, 475, 295, 411, click_x=612)  # Review from the discussion instead
    time.sleep(.65)
    s.shot("review-from-discussion")
    primary(s, 565, 585, 745)
    log_is(s, *expected, "Discussion 11")
    assert native.read(path)["trust"]["on_open"]["tool"] == "list_stories"
    assert not server.serial


def changed_script(ui, server, ms):
    s = Session(ui)
    assert s.data(NAME)["log"][-1] == "Discussion 11"
    with Frames(ui) as frames:
        # The original fixture shows its blue sky and sun beside the chat dock.
        frames.until(lambda f: f.near(194, 175, (149, 196, 204))
                     and f.near(650, 208, (255, 245, 205)), "original page after code change")
    s.shot("changed-script")
    assert not server.serial


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--article", action="store_true")
    args = parser.parse_args()
    if args.article:
        launch(options(args.name, args.release),
               lambda *a: install(*a, article=True), prepare=lambda *a: prepare(*a, article=True))
        # Model a reader installed before the numeric ID pattern was recognized.
        folder = native.profile(native.folder(args.name))/"extensions"/"preferences"/"reads"
        path, = folder.glob("*.json")
        saved = native.read(path)
        del saved["trust"]["tools"]["read_article"]
        native.write(path, saved)
        launch(options(args.name, args.release, resume=True), articles)
        print("PASS", args.name, flush=True)
        raise SystemExit
    launch(options(args.name, args.release), install, prepare=prepare)
    launch(options(args.name, args.release, resume=True), resume)
    scripts = native.profile(native.folder(args.name))/"tools"/"sites"/"reader.json"
    pack = native.read(scripts)
    pack["tools"][0]["code"] = "return ['33'];"
    native.write(scripts, pack)
    launch(options(args.name, args.release, resume=True), changed_script)
    print("PASS", args.name, flush=True)
