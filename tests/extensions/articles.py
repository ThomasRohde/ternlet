"""Opt-in native reader journey. --publisher contacts the public article once."""
import argparse
import time

from acceptance import Session, options
from desktop import REPO, launch, native
from trusted_reads import prepare, primary

SOURCE = REPO / "examples/extensions/hn-reader"
NAME = "HN · Story Reader"


def seed(profile, origin):
    prepare(profile, origin)
    path, = (profile / "extensions").glob("*.json")
    record = native.read(path)
    manifest = native.read(SOURCE / "manifest.json")
    manifest.update(scope=origin + "/homes", articleLinks="a.story")
    files = {k: (SOURCE / ("panel." + k)).read_text(encoding="utf-8") for k in ("js","css","html")}
    # Save structural assertions only, never a copy of the publisher text.
    files["js"] += """
new MutationObserver(() => {
  const a = document.querySelector('article')
  ternlet.storage.set('result', {
    paragraphs:a.querySelectorAll('p').length, items:a.querySelectorAll('li').length,
    thread:a.querySelectorAll('.thread').length, error:a.textContent.includes('Try again'),
    source:a.textContent.includes('Original title · Lucky'),
    missing:a.textContent.includes('no longer on the current listing')
  }).catch(()=>{})
}).observe(document.querySelector('article'), {childList:true,subtree:true})
"""
    record["draft"]["package"] = dict(sdk=1, manifest=manifest, files=files)
    native.write(path, record)
    scripts = profile / "tools/sites/reader.json"
    tools = native.read(scripts)
    listing, discussion = tools["tools"]
    listing["code"] = """
const a = document.createElement('a')
a.className = 'story'
a.href = 'https://simmsreeve.com/blog/lucky/'
a.textContent = 'Lucky'
document.body.prepend(a)
return {stories:[
 {id:'11',title:"Anthropic Wants to End Humanity's Good Fortunes",site:'simmsreeve.com',
  url:a.href,user:'ISNIT',age:'1 hour ago',points:496,comments:200},
 {id:'22',title:'A link no longer on the page',site:'example.org',url:'https://example.org/missing',comments:2}
]}
"""
    discussion["inputSchema"]["properties"].update(max_comments=dict(type="integer"), max_chars=dict(type="integer"))
    discussion["code"] = """return {comments:[
        {user:'sample',text:'Good read.'},{user:'reader',depth:1,text:'Thanks for sharing!'}]}"""
    native.write(scripts, tools)


def journey(ui, server, ms):
    s = Session(ui)
    s.click(1148, 54)
    time.sleep(.5)
    s.shot("library")
    primary(s, 946, 320, 450)
    time.sleep(.9)
    s.shot("sample")
    s.click(1236, 97)
    time.sleep(.65)
    ui.command("wheel 1090 689 -96")
    time.sleep(.6)
    s.shot("install")
    primary(s, 1108, 460, 815)
    native.wait(lambda: s.record(NAME)["installed"], 6)
    time.sleep(.8)
    s.click(1194, 97)
    time.sleep(.7)
    s.shot("ready")
    s.web(215, 144)
    time.sleep(.7)
    s.shot("request")
    s.click(610, 289)
    time.sleep(.7)
    s.shot("review")
    primary(s, 565, 585, 810)
    time.sleep(1.3)
    s.shot("listing")

    def result():
        return s.data(NAME).get('result', {})

    if args.publisher:
        s.web(170, 265)
        native.wait(lambda: result().get('error') or result().get('paragraphs',0) > 2, 20)
        time.sleep(.5)
        s.shot("story")
        assert result()['source'] and result()['items'] >= 5, result()
        s.web(570, 199)
        time.sleep(1)
        s.shot("discussion")
        native.wait(lambda: result().get('thread') == 2, 6)
        s.web(452, 199)
        native.wait(lambda: result().get('items',0) >= 5, 4)
        s.web(1315, 198)
        time.sleep(.4)
        s.shot("focus")
        s.web(1315, 198)
        time.sleep(.4)
        s.web(1200, 198)
        time.sleep(.7)
        s.shot("original-confirm")
        s.click(441, 270)  # Deny navigation and keep the story open
        time.sleep(.6)
    s.web(164, 382)
    time.sleep(.7)
    s.shot("missing")
    assert result().get('missing'), result()
    assert not server.serial


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("--publisher", action="store_true")
    args = parser.parse_args()
    launch(options(args.name), journey, prepare=seed)
    print("PASS", args.name, flush=True)
