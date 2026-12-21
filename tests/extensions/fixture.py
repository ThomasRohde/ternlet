"""Local-only property and agent fixtures. The model never reads an account key."""
from http.server import ThreadingHTTPServer
import json
import mimetypes
from pathlib import Path
import sys
import threading
import time
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
# Keep this suite's desktop.py ahead of the other fixture drivers.
sys.path.insert(1, str(HERE.parent / "agent-files"))
sys.path.insert(2, str(HERE.parent / "permissions"))
import model
from kinetic import NativeHandler

TOOL = "ternlet_local_extension"
PROMPTS = {
    "property": "Build a property advisor for this page with a mortgage estimate, adjustable rate and down payment, and a shortlist to compare homes.",
    "reader": "Build a property advisor for this page, then show that same preview across the entire tab.",
    "renovation": "Add renovation costs to the loan and show the total price per square metre in the shortlist.",
    "repair": "Repair the advisor for this changed layout. Keep the old selectors working too.",
    "workspace": "Build a browser extension to organize my tabs by site and save workspaces for later.",
    "studio": "Make a control panel for this Kinetic Studio model with finishes for selected parts, camera and playback controls.",
    "error": "Make a diagnostic preview with a deliberate runtime error.",
    "safety": "Make a panel to verify the SDK restrictions.",
    "custom": "Create a reviewed custom site reader and a panel that uses it.",
    "working": "Check the page information repeatedly while I adjust the panel.",
    "live": "Build an interactive side panel for this property website. Show me the price per square metre including renovation costs I can adjust with a slider. Use an illustrative sample while disconnected. Test the slider and leave it in preview.",
}

def package(name, origin):
    folder = REPO / "examples/extensions" / name
    manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    if "scope" in manifest:
        manifest["scope"] = manifest["scope"].replace("http://127.0.0.1:41731", origin)
    files = {k:(folder / f"panel.{k}").read_text(encoding="utf-8") for k in ("html","css","js")}
    return dict(sdk=1, manifest=manifest, files=files)


def scenario(name, origin):
    """Build the next tool call from the preceding real tool result."""
    def author(action, **kw):
        return TOOL, dict(action=action, **kw)
    if name == "working":
        # A real bounded series of tool calls, with controlled model latency.
        for i in range(7):
            time.sleep(.75)
            yield "browser_get_page_info", {}
        return "Finished checking the listing."
    guide = yield author("guide")
    identity = guide.get("selected") or {}
    if name == "reader":
        assert "present" in guide["guide"]
        version = yield author("create",package=package("property",origin),separate=bool(identity))
        target = dict(id=version["id"],revision=version["revision"])
        report = yield author("test",**target,step={"selector":"#rate","action":"input","value":"4.2"})
        assert "4.2%" in report["text"]
        moved = yield author("present",**target,view="page")
        assert moved["view"]=="page" and moved["temporary"] and not moved["defaultChanged"]
        report = yield author("test",**target)
        assert "4.2%" in report["text"] and not report["diagnostics"] and not report["overflow"]
        return "The same preview now fills the tab. Choose Review to connect or install it."
    if name in ("renovation","repair"):
        old = yield author("inspect", id=identity["id"])
        target = dict(id=old["id"], revision=old["revision"])
        if name == "repair":
            dom = yield "browser_inspect_dom", {}
            assert "price" in str(dom) or "kr." in str(dom)
            manifest = old["package"]["manifest"]
            manifest["fields"]["price"] = "[data-home=price], [data-listing=price]"
            edits = [dict(file="manifest",text=json.dumps(manifest))]
        else:
            edits = [
                dict(file="html",find="</fieldset>", text='<label style="margin-top:12px" for="works">Renovation (kr.) <input type="number" step="10000" min="0" max="2000000" id="works" value="0"></label></fieldset>'),
                dict(file="js",find="['down','rate','years']",text="['down','rate','years','works']"),
                dict(file="js",find="const principal=p.price*(1-down/100)",text="const works=Math.min(2000000,Math.max(0,settings().works||0)); const principal=p.price*(1-down/100)+works"),
                dict(file="js",find="row.querySelector('small').textContent=amount(p.price)+'  ·  '+p.area+' m²'",text="row.querySelector('small').textContent=amount(p.price)+'  ·  '+amount((p.price+Math.max(0,Math.min(2000000,settings().works||0)))/p.area)+'/m²'"),
                dict(file="html",find="loan plus owner",text="loan including renovation plus owner"),
            ]
        version = yield author("edit", **target, edits=edits)
    else:
        page = yield "browser_get_page_info", {}
        if name == "property":
            dom = yield "browser_inspect_dom", {}
            assert "Strandgade" in str(dom) or "kr." in str(dom)
        if name == "studio":
            assert "scene_inspect" in str(page)
            yield "scene_inspect", {"detail":"summary"}
        if name == "workspace":
            yield "browser_list_tabs", {}
        if name == "error":
            pkg = dict(sdk=1,manifest=dict(name="Diagnostics",description="Test error recovery"),files=dict(html="<h2>Diagnostics</h2>",js="throw new Error('Try repairing this test panel')"))
        elif name == "safety":
            pkg = dict(sdk=1,manifest=dict(name="Isolation check",description="Check local access"),
                       files=dict(html="<h2>Panel isolation</h2><pre></pre>",js=(HERE/"isolation.js").read_text()))
        elif name == "custom":
            adapter = {"name":"listing_headline","description":"Read only the listing address",
                       "inputSchema":{"type":"object","properties":{}},
                       "annotations":{"readOnlyHint":True,"destructiveHint":False},
                       "code":"return {title: document.querySelector('h1')?.innerText}"}
            yield "browser_save_custom_tools", dict(tools=[adapter],pathPrefix="/homes")
            pkg = dict(sdk=1,manifest=dict(name="Listing name",description="Read with a saved site adapter",scope=origin+"/homes",tools=[dict(name="listing_headline",custom=True)]),
                       files=dict(html="<button>Read address</button><h2></h2>",js="document.querySelector('button').onclick=async()=>document.querySelector('h2').textContent=(await ternlet.site.callTool('listing_headline')).title"))
        else:
            pkg = package(name,origin)
        version = yield author("create",package=pkg,separate=bool(identity))
    target = dict(id=version["id"],revision=version["revision"])
    yield author("validate",**target)
    step = {"property":{"selector":"#rate","action":"input","value":"4.2"},
            "renovation":{"selector":"#works","action":"input","value":"120000"}}.get(name, {})
    report = yield author("test",**target,step=step)
    assert "text" in report and not report["overflow"], str(report)[:200]
    if name != "error":
        assert not report["diagnostics"], report["diagnostics"]
    if name == "property":
        assert "4.2%" in report["text"]
        row = dict(address="Sample courtyard",price="2.400.000 kr.",area="80 m²",dues="2.050 kr.")
        changed = yield author("test",**target,step=dict(action="fields",fields=row))
        assert "Sample courtyard" in changed["text"] and "2.400.000" in changed["text"]
    if name == "safety":
        assert "FAIL" not in report["text"]
    if name == "error":
        return "The panel reported the expected test error. Close it or ask me to repair it."
    return "I tested the preview beside your page. Choose Review to connect it or keep it."


class Handler(NativeHandler):
    def do_POST(self):
        if not self.server.scripted:
            return self.send_error(404)
        super().do_POST()

    def do_GET(self):
        if self.headers.get("Host") != self.server.authority:
            return self.send_error(403)
        path = urlsplit(self.path).path
        if path in ["/homes/0","/homes/1","/homes/2","/canal.js"]:
            file = REPO / "fixtures/properties" / ("canal.js" if path.endswith(".js") else "index.html")
        elif path.startswith("/kinetic-studio/") and self.server.studio:
            directory = self.server.studio
            file = (directory / (path[len("/kinetic-studio/"):] or "index.html")).resolve()
            if not file.is_relative_to(directory) or not file.is_file():
                return self.send_error(404)
        else:
            return self.send_error(404)
        data = file.read_bytes()
        self.send_response(200)
        mime = mimetypes.guess_type(file)[0] or "application/octet-stream"
        if file.suffix == ".js":
            mime="text/javascript"
        self.send_header("Content-Type",mime+"; charset=utf-8" if mime.startswith("text/") else mime)
        self.send_header("Content-Length",str(len(data)))
        self.send_header("Cache-Control","no-store")
        self.end_headers()
        self.wfile.write(data)
        if path == "/canal.js" and not self.server.home_loaded.is_set():
            self.server.home_first=time.monotonic()
            self.server.home_loaded.set()

    def log_message(self,*args):
        pass


class Server(ThreadingHTTPServer):
    def __init__(self, root, port=0, studio=None, *, scripted=True):
        self.root=root
        self.scripted=scripted
        self.studio=studio
        self.lock=threading.Lock()
        self.tasks={}
        self.home_loaded=threading.Event()
        self.serial=0
        super().__init__(("127.0.0.1",port),Handler)
        self.authority=f"127.0.0.1:{self.server_port}"
        self.origin=f"http://{self.authority}"
        threading.Thread(target=self.serve_forever,daemon=True).start()

    def exchange(self,request):
        with self.lock:
            self.serial+=1
            index=self.serial
            last=request["messages"][-1]
            record={"sequence":index}
            try:
                assert request["model"]=="fixture"
                assert TOOL in [t["function"]["name"] for t in request["tools"]]
                if last["role"]=="user":
                    text=last["content"].strip()
                    name=next((k for k,v in PROMPTS.items() if text.endswith(v) or
                               text.lower().endswith(" "+k) or text.lower().splitlines()[-1]==k),None)
                    if not name or name=="live":
                        return model.reply({"text":"This demo uses a local script. Send property, reader, renovation, repair, workspace or studio. For open-ended prompts, launch Try-Extensions.cmd --agent."},index,record)
                    task=scenario(name,self.origin)
                    output=None
                else:
                    name,task,action=self.tasks.pop(last["tool_call_id"])
                    text=last["content"]
                    assert not text.startswith("Error:"), text[:200]
                    try:
                        output=json.loads(text)
                    except ValueError:
                        output=text
                    if action=="test":
                        record["rendered"]=output
                record["scenario"]=name
                try:
                    tool,args=task.send(output)
                    self.tasks[f"call_{index:04}"]=(name,task,args.get("action",tool))
                    record["tool"]=tool
                    record["action"]=args.get("action")
                    step=dict(tool=tool,args=args)
                except StopIteration as done:
                    step={"text":str(done.value)}
                    record["complete"]=True
            except Exception as exc:
                record["error"]=str(exc)[:280] or type(exc).__name__
                step={"text":"Fixture stopped. "+record["error"]}
            with (self.root/"events.jsonl").open("a",encoding="utf-8") as log:
                log.write(json.dumps(record,ensure_ascii=False)+"\n")
            return model.reply(step,index,record)
