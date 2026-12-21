"""Check offline navigation, deep links, reading and keyboard access on Windows."""
import argparse
import time
import uuid

from native import ALIAS, ORIGIN, Client, Handbook, native


def inspect(w):
    w.size(1480, 900)
    w.ready(native.CANVAS, "#home")
    w.point_click(1456, 54)  # Collapse the dock for the three-column layout.
    time.sleep(.6)
    w.point_click(260, 54)
    time.sleep(.5)
    w.type(ALIAS)
    time.sleep(.5)
    w.key("return")
    w.ready("", ".hero")
    w.shot("home-wide")
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        p.key("/", 191)
        p.wait("document.activeElement?.id==='query'")
        p.input("pqrxyzabc")
        p.wait("document.querySelector('#results').textContent.includes('No guides')")
        w.shot("no-results")
        p.eval("document.querySelector('#query').select()")
        p.input("permissons")
        p.wait("document.querySelector('#results a')?.pathname==='/agents/permissions'")
        p.key("ArrowDown", 40)
        assert p.eval("document.querySelector('#match1')?.getAttribute('aria-selected')==='true'")
        p.key("ArrowUp", 38)
        w.shot("keyboard")
        p.key("Enter", 13)
    w.ready("agents/permissions", ".shot")
    with w._fixture_page(ORIGIN + "agents/permissions") as ws:
        p = Client(ws)
        p.wait("document.querySelector('.shot img').naturalWidth > 0")
        assert p.eval("document.querySelector('.toc').clientWidth>0")
        w.shot("guide-wide")
        p.click(".shot")
        p.wait("document.querySelector('#zoom[open] img')?.naturalWidth>0")
        w.shot("zoom")
        p.click("#zoom .dismiss")
        p.click(".toc a")
    target = "agents/permissions#pick-a-mode"
    w.ready(target, "#pick-a-mode")
    session = native.profile(w.root) / "session.json"
    native.wait(lambda: native.read(session)["tabs"][0]["url"] == ALIAS + "/" + target)
    with w._fixture_page(ORIGIN + target) as ws:
        p = Client(ws)
        assert p.eval("document.querySelector('#pick-a-mode').getBoundingClientRect().top < 95")
        w.shot("section")
        # Observe proposed clipboard content without changing the system clipboard.
        p.eval("Object.defineProperty(navigator,'clipboard',{value:{"
               "writeText:async text=>{window.copied=text}}});true")
        p.click(".copy-link")
        assert p.eval("window.copied") == ALIAS + "/" + target
        p.click(".brand")
    w.ready("", ".hero")
    with w._fixture_page(ORIGIN) as ws:
        Client(ws).click("a[href='/canvas/first-canvas']")
    w.ready("canvas/first-canvas", "pre .copy")
    with w._fixture_page(ORIGIN + "canvas/first-canvas") as ws:
        p = Client(ws)
        p.eval("Object.defineProperty(navigator,'clipboard',{value:{"
               "writeText:async text=>{window.copied=text}}});true")
        p.click("pre .copy")
        assert p.eval("window.copied?.startsWith('Compare July')")
        w.shot("example")
        p.eval("document.querySelector('article .pager').scrollIntoView();true")
        time.sleep(.5)
        w.shot("related")
    w.point_click(260, 54)
    time.sleep(.5)
    w.type(ALIAS + "/retired-example")
    w.key("return")
    w.ready("retired-example", ".library")
    with w._fixture_page(ORIGIN + "retired-example") as ws:
        p = Client(ws)
        assert p.eval("document.querySelector('h1').textContent.includes('find that guide')")
        w.shot("missing")
        p.click(".home-link")
    w.ready("", ".hero")
    w.size(570, 700)
    with w._fixture_page(ORIGIN) as ws:
        p = Client(ws)
        p.wait("document.documentElement.scrollWidth <= innerWidth")
        w.shot("home-narrow")
        p.click(".guide")
    w.ready("getting-started", ".topics-toggle")
    with w._fixture_page(ORIGIN + "getting-started") as ws:
        p = Client(ws)
        p.click(".topics-toggle")
        p.wait("document.querySelector('.library.expanded').clientWidth>0")
        w.shot("topics")
        assert p.eval("document.documentElement.scrollWidth <= innerWidth")
    print("Verified address entry, keyboard search, image zoom, anchor, copy targets, "
          "unknown guide and narrow navigation.", flush=True)


def check_catalog(w, width):
    """Visit every real document from the installed navigation tree."""
    w.size(width, 890)
    page = "getting-started"
    with w._fixture_page(ORIGIN + page) as ws:
        links = Client(ws).eval("""
            [...document.querySelectorAll('.library details a')].map(a=>({
              slug:a.pathname.slice(1),title:a.textContent,
              topic:a.closest('details').querySelector('summary').textContent
            }))
        """)
    assert links and len({row["slug"] for row in links}) == len(links)
    for row in links:
        slug = row["slug"]
        if slug != page:
            with w._fixture_page(ORIGIN + page) as ws:
                Client(ws).send("Page.navigate", url=ORIGIN + slug)
            w.ready(slug, "article .prose")
        page = slug
        with w._fixture_page(ORIGIN + page) as ws:
            p = Client(ws)
            p.eval("document.querySelectorAll('article img').forEach(img=>img.loading='eager')")
            p.wait("[...document.querySelectorAll('header img, article img, img[src]')]"
                   ".every(img=>img.complete && img.naturalWidth>0)")
            assert p.eval("document.querySelector('h1').textContent") == row["title"], row
            assert p.eval("document.documentElement.scrollWidth <= innerWidth"), row
            assert p.eval("[...document.links].every(a=>a.origin===location.origin)"), row
            assert p.eval("""[...document.querySelectorAll('.toc a')].every(
                a=>document.getElementById(a.hash.slice(1)))"""), row
            assert p.eval("document.querySelector('.library [aria-current=page]').pathname===location.pathname")
            row.update(p.eval("""({
                summary:document.querySelector('.deck').textContent,
                sections:[...document.querySelectorAll('.prose h2')].map(h=>h.id),
                actions:[...document.querySelectorAll('button.action')].map(b=>b.textContent),
                prompts:document.querySelectorAll('pre .copy').length,
                images:[...document.querySelectorAll('.shot img')].map(i=>i.getAttribute('src'))
            })"""))
            if slug in ("agents/parallel-agents", "canvas/first-canvas", "browser/command-palette",
                        "agents/setup", "extensions", "extensions/build", "extensions/manage",
                        "troubleshooting", "whats-new", "webmcp/playground"):
                w.shot("article-" + slug.replace("/", "-"))
    native.write(w.root / "inventory.json", links)
    print(f"Verified {len(links)} documents and their resources in WebView2 at {width}px.", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--build", choices=["debug", "release"], default="debug")
    parser.add_argument("--dark", action="store_true")
    parser.add_argument("--all", action="store_true", help="Visit every article in the installed catalog")
    args = parser.parse_args()
    name = "reading-" + uuid.uuid4().hex[:8]
    root = native.folder(name)
    native.prepare(name, "empty", dark=args.dark)
    print(root, flush=True)
    native.write(root / "fixture.json", dict(sites=[ORIGIN]))
    w = Handbook.launch(name, args.build)
    try:
        try:
            inspect(w)
            if args.all:
                check_catalog(w, 1480)
        except Exception:
            w.shot("reading-failure")
            raise
    finally:
        w.close()


if __name__ == "__main__":
    main()
