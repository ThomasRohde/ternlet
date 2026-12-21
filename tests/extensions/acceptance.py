"""Native acceptance through public surfaces only. Use a fresh name per invocation."""
import argparse
import json
from pathlib import Path
import time
from types import SimpleNamespace
from desktop import Desktop, PROMPTS, REPO, launch, native, web_click
from frames import Frames, changed
from PIL import Image


def options(name,release=False,**kw):
    return SimpleNamespace(name=name,release=release,baseline=kw.get("baseline",False),
                           dark=kw.get("dark",False),studio=kw.get("studio"),dock=452,
                           resume=kw.get("resume",False),live=False,offline=False)


class Session:
    def __init__(self,ui):
        self.ui=ui
        self.root=ui.root
        self.profile=native.profile(self.root)
        self.library=self.profile/"extensions"
        self.events=self.root/"events.jsonl"

    def click(self,x,y):
        self.ui.command(f"click {x} {y}")

    def web(self,x,y,text=None):
        def target():
            try:
                web_click(self.ui,x,y,text=text)
                return True
            except RuntimeError as exc:
                if "No unique renderer" in str(exc):
                    return False
                raise
        native.wait(target,8)

    def shot(self,name):
        self.ui.snap(name)
        print("Checkpoint",name,flush=True)
        with Image.open(self.root/(name+".png")) as picture:
            return picture.resize((1360,round(picture.height*1360/picture.width)))

    def records(self):
        return [native.read(p) for p in self.library.glob("*.json")]

    def record(self,name):
        for r in self.records():
            latest=r.get("installed") or r.get("draft")
            if latest and latest["package"]["manifest"]["name"]==name:
                return r

    def data(self,name):
        r=self.record(name)
        if r:
            path=self.library/"data"/(r["id"]+".json")
            if path.exists():
                return native.read(path)
        return {}

    def log(self):
        if not self.events.is_file():
            return []
        return [json.loads(s) for s in self.events.read_text(encoding="utf-8").splitlines() if s]

    def submit(self,name,y=687):
        if name not in ("repair","renovation"):
            self.click(1057,y)
        self.ui.command("text "+PROMPTS[name])
        # Send through the native control. Key routing also depends on which
        # desktop window has focus at the moment Return is delivered.
        self.click(1322,749 + (212 if y > 845 else 0))

    def ask(self,name,y=687):
        n=len(self.log())
        self.submit(name,y)
        def complete():
            for record in self.log()[n:]:
                assert "error" not in record,record
                if record.get("complete") and record.get("scenario")==name:
                    return record
        receipt=native.wait(complete,30)
        time.sleep(.65)
        print("Scripted",name,"completed",flush=True)
        return receipt.get("rendered")

    def review(self,apply_x,apply_y):
        self.click(1236,97)
        time.sleep(.65)
        self.click(apply_x,apply_y)
        time.sleep(1.0)

    def wait_for_advisor(self):
        with Frames(self.ui) as frames:
            frames.until(lambda f:f.near(944,315,(7,87,79)), "the monthly estimate")

    def wait_for_workspaces(self):
        with Frames(self.ui) as frames:
            frames.until(lambda f:f.near(1290,619,(157,148,214)), "the Save button for three tabs")


def property_create(ui,server,hwnd_ms):
    s=Session(ui)
    trace=s.ask("property")
    assert "Sample courtyard" in trace["text"] and "2.400.000" in trace["text"]
    assert not trace["overflow"] and not trace["diagnostics"]
    name="Property Advisor"
    r=s.record(name)
    assert r and not r["installed"] and r["grant"] is None
    ui.command("move 1160 96")
    s.shot("disconnected")
    s.review(1034,562)
    s.wait_for_advisor()
    s.shot("connected")
    s.web(1288,216)
    with Frames(ui) as frames:
        frames.until(lambda f:f.rgb(1277,209)[0]>200, "saved trial listing")
    time.sleep(.35)
    assert not s.data(name),"A trial must only write to temporary storage"
    s.review(1152,562)
    s.wait_for_advisor()
    s.shot("installed")
    r=s.record(name)
    assert r["installed"] and r["grant"]=={} and r["enabled"]
    assert s.data(name)["advisor"]["shortlist"][0]["address"]=="Strandgade 42"
    s.web(1115,499)
    s.web(1104,555)
    s.click(348,15)
    time.sleep(.75)
    s.web(1302,207)
    current=s.data(name)["advisor"]
    assert current["settings"]["down"]!=20 and current["settings"]["rate"]!=3.5
    assert current["shortlist"][-1]["address"]=="Toldbodgade 8"
    s.web(836,112)
    time.sleep(.95)
    s.web(1302,207)
    current=s.data(name)["advisor"]
    assert [row["address"] for row in current["shortlist"]]==["Strandgade 42","Toldbodgade 8","Havneholmen 16"]
    s.web(1040,144)
    s.shot("three-homes")
    native.write(s.root/"before.json",current)
    s.click(122,16)
    time.sleep(.4)


def property_resume(ui,server,hwnd_ms):
    s=Session(ui)
    name="Property Advisor"
    expected=native.read(s.root/"before.json")
    assert s.data(name)["advisor"]==expected
    s.shot("startup")
    s.click(1144,54)
    s.wait_for_advisor()
    s.web(1040,144)
    s.shot("resumed")
    assert server.serial==0,"Installed companion should work without an agent"
    s.click(1254,97)
    s.ask("renovation")
    r=s.record(name)
    assert r["installed"]["revision"]==1 and r["draft"]["revision"]==3
    assert "Renovation" in r["draft"]["package"]["files"]["html"]
    s.review(1124,562)
    assert s.record(name)["installed"]["revision"]==3
    assert s.data(name)["advisor"]==expected
    s.ui.command("resize 1360 1060")
    with Frames(ui) as frames:
        region=(957,291,1074,330)
        amount=frames.capture().crop(region)
        s.web(106,908)
        frames.until(lambda f:changed(amount,f.crop(region)), "a live price reduction")
    s.web(272,909)
    time.sleep(.55)
    s.shot("missing-price")
    s.click(996,164)
    s.ask("repair",907)
    r=s.record(name)
    assert "data-listing" in r["draft"]["package"]["manifest"]["fields"]["price"]
    s.review(1124,562)
    assert s.record(name)["installed"]["revision"]==5
    frame=s.shot("fixed")
    assert s.data(name)["advisor"]==expected
    assert frame.getpixel((944,315))[0]<30, "The estimate has not returned"
    s.click(1312,97)
    s.shot("history")
    s.click(996,682)
    time.sleep(.65)
    s.shot("restore-version")
    s.click(1044,562)
    time.sleep(.9)
    assert s.record(name)["installed"]["revision"]==1
    assert s.data(name)["advisor"]==expected
    s.click(1312,97)
    s.shot("rolled-back")
    s.click(1122,495)
    time.sleep(.65)
    assert not s.record(name)["enabled"] and s.record(name)["grant"] is None
    assert s.data(name)["advisor"]==expected
    s.shot("revoked")


def wait_for_page(ui):
    with Frames(ui) as frames:
        frames.until(lambda f: f.near(620,282,(7,87,79)) and f.near(159,302,(251,253,252)),
                     "the full-width Property Advisor")


def page_create(ui,server,hwnd_ms):
    s=Session(ui)
    name="Property Advisor"
    prefs=s.library/"preferences"/"site-views.json"
    report=s.ask("reader")
    assert "4.2%" in report["text"] and not report["overflow"]
    wait_for_page(ui)
    assert not prefs.exists() and not s.record(name)["installed"]
    s.shot("page-preview")
    s.click(1020,96)  # Review the draft, then keep it.
    time.sleep(.8)
    s.click(1146,562)
    native.wait(lambda: s.record(name)["installed"])
    wait_for_page(ui)
    s.web(920,205)
    native.wait(lambda: s.data(name).get("advisor",{}).get("shortlist"))
    data=s.data(name)["advisor"]
    assert data["shortlist"][0]["address"]=="Strandgade 42"
    assert not prefs.exists(), "Installation alone must not change a default"
    s.web(496,141)  # Shortlist is local UI state. A remount loses it.
    s.shot("page-selected")
    with Frames(ui) as frames:
        region=(400,170,960,407)
        selected=frames.capture().crop(region)
        s.click(1112,95)
        frames.until(lambda f: f.near(159,302,(242,232,209)), "the original listing")
        s.shot("page-original")
        s.click(1112,95)
        frames.until(lambda f:not changed(selected,f.crop(region)), "the same open shortlist")
        s.click(1211,96)  # Move to the dock, then back.
        time.sleep(.5)
        s.shot("page-docked")
        assert changed(selected,frames.capture().crop(region))
        s.click(1193,96)
        frames.until(lambda f:not changed(selected,f.crop(region)), "undocking without restarting")
        s.web(417,141)
    wait_for_page(ui)
    s.click(991,95)
    scope=server.origin+"/homes"
    saved=native.wait(lambda: native.read(prefs).get(scope) if prefs.exists() else None)
    assert saved["view"]==dict(id=s.record(name)["id"],version=1)
    s.click(1339,95)  # A single-visit dismissal.
    with Frames(ui) as frames:
        frames.until(lambda f:f.near(159,302,(209,139,112)), "the website after dismissal")
        s.click(335,17)
        wait_for_page(ui)
        s.shot("page-second-tab")
        s.click(779,17)
        frames.until(lambda f:f.near(106,461,(181,41,24)) and f.near(1120,220,(255,213,97)),
                     "the Canvas button and illustration without a site view")
        s.click(123,17)
        frames.until(lambda f:f.near(159,302,(209,139,112)), "the first tab still dismissed")
    s.click(79,54)
    wait_for_page(ui)
    assert native.read(prefs)=={scope:saved}


def page_resume(ui,server,hwnd_ms):
    s=Session(ui)
    prefs=s.library/"preferences"/"site-views.json"
    wait_for_page(ui)
    assert server.serial==0, "Opening a default must not call the agent"
    s.shot("page-restart")
    s.click(993,95)
    native.wait(lambda: native.read(prefs)=={})
    s.click(1339,95)
    s.click(79,54)
    time.sleep(1)
    with Frames(ui) as frames:
        frames.until(lambda f:f.near(159,302,(209,139,112)), "the unpinned website")
    s.click(1115,54)
    time.sleep(.5)
    s.shot("page-library")
    s.click(1114,410)
    wait_for_page(ui)
    assert native.read(prefs)=={}
    s.click(991,95)
    native.wait(lambda: native.read(prefs))
    s.click(1308,95)
    time.sleep(.6)
    s.shot("page-manage")
    s.click(1122,495)
    native.wait(lambda: not s.record("Property Advisor")["enabled"])
    assert s.record("Property Advisor")["grant"] is None
    assert native.read(prefs)=={}
    assert server.serial==0
    s.shot("page-revoked")


def workspace(ui,server,hwnd_ms):
    s=Session(ui)
    s.ask("workspace")
    s.review(1150,508)
    r=s.record("Workspaces")
    assert r and r["installed"] and r["enabled"]
    s.wait_for_workspaces()
    s.shot("workspaces")
    # Give the child renderer focus before delivering WM_CHAR directly.
    s.web(1052,622)
    time.sleep(.45)
    s.web(1052,622,text="Harbour homes")
    s.shot("named")
    with Frames(ui) as frames:
        frames.until(lambda f:f.rgb(1290,619)[0] < 120, "enabled Save control")
    s.web(1290,622)
    native.wait(lambda:s.data("Workspaces"),5)
    rows=s.data("Workspaces")["workspaces"][0]["links"]
    assert [row["url"] for row in rows]==[server.origin+"/homes/"+str(i) for i in range(3)]
    s.shot("saved")
    s.web(1080,379)
    with Frames(ui) as frames:
        frames.until(lambda f:f.rgb(191,169)[0]>222 and f.rgb(191,169)[1]<222, "revisited second listing")
    # Move off the dock before clicking the third tab's close button.
    ui.command("move 669 16")
    time.sleep(.25)
    s.click(669,16)
    with Frames(ui) as frames:
        frames.until(lambda f:f.rgb(1210,496)[0]<120, "enabled Restore button")
    s.web(1240,509)
    review=s.shot("restore-review")
    assert review.getpixel((1008,234))[0]<130
    s.click(1044,239)
    time.sleep(.95)
    s.shot("restored")
    assert s.data("Workspaces")["workspaces"][0]["links"]==rows
    assert len([r for r in s.log() if r.get("complete")])==1


def diagnostics(ui,server,hwnd_ms):
    s=Session(ui)
    out=s.ask("safety")
    assert out["text"].count(" OK")==6 and "FAIL" not in out["text"]
    s.shot("disconnected-checks")
    out=s.ask("error")
    assert any("Try repairing this test panel" in d for d in out["diagnostics"])
    s.shot("recoverable-error")
    s.click(1340,98)
    s.ask("property")
    s.shot("recovered")


def run(name,case,release):
    first=options(name,release)
    if case=="site":
        launch(first,property_create)
        launch(options(name,release,resume=True),property_resume)
    elif case=="page":
        launch(first,page_create)
        launch(options(name,release,resume=True),page_resume)
    elif case=="tabs":
        launch(first,workspace)
        session=native.read(native.profile(native.folder(name))/"session.json")
        pages=[tab["url"] for tab in session["tabs"]]
        assert len(pages)==4 and pages[-1].endswith("/homes/2"),pages
    elif case=="diagnostics":
        launch(first,diagnostics)
    print("PASS",name,case,flush=True)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("case",choices=("site","page","tabs","diagnostics"))
    parser.add_argument("--release",action="store_true")
    args=parser.parse_args()
    run(args.name,args.case,args.release)
