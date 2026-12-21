"""Operate only the verified development copy under target/extension-runs."""
import argparse
import filecmp
import os
from pathlib import Path
import shutil
import subprocess
import time
from fixture import PROMPTS, REPO, Server
from native import Desktop, native, wc, gui, USER

native.OUT=REPO/"target"/"extension-runs"

def launch(options,exercise=None,*,prepare=None):
    directory=native.folder(options.name)
    profile=native.profile(directory)
    profile.mkdir(parents=True,exist_ok=options.resume)
    metadata=directory/"instance.json"
    if metadata.exists():
        prior=native.read(metadata)
        try:
            # Windows may have recycled an old process ID between test launches.
            if native.psutil.Process(prior["pid"]).create_time()==prior["started"]:
                raise RuntimeError("Test copy already running")
        except native.psutil.NoSuchProcess:
            pass
    program=directory/"ternlet.exe"
    source=REPO/"target"/("baseline.exe" if options.baseline else ("release" if options.release else "debug")+"/ternlet.exe")
    if options.release and options.baseline:
        source=REPO/"target/extension-baseline-src/target/release/ternlet.exe"
    if not (options.resume and program.is_file() and filecmp.cmp(source,program,shallow=False)):
        shutil.copy2(source,program)
    port_file=directory/"port.txt"
    studio=options.studio.resolve() if options.studio else None
    if studio and (studio.name!="dist" or not (studio/"kinetic.svg").is_file()):
        raise RuntimeError("Expected Kinetic Studio dist")
    server=Server(directory,int(port_file.read_text()) if options.resume else 0,studio,scripted=not options.live)
    port_file.write_text(str(server.server_port))
    origin=server.origin
    if options.live and not os.getenv("OPENAI_API_KEY"):
        raise ValueError("This optional test needs a configured Direct API provider")
    if options.resume:
        prior=native.read(profile/"settings.json")
        if options.offline and prior.get("directApi",{}).get("baseUrl")=="https://api.openai.com/v1":
            prior["directApi"]=dict(baseUrl=origin+"/v1",model="fixture",apiKey="")
            native.write(profile/"settings.json",prior)
        if options.live or prior.get("directApi",{}).get("baseUrl")!=origin+"/v1":
            raise ValueError("Resume only scripted runs with the original fixture")
    else:
        config=dict(restoreSession=True,darkMode=options.dark,edgeImportDismissed=True,
                    selectedAgent="directApi",autoUpdate=dict(autoCheck=False),approvalTimeoutSecs=180,
                    agentAttentionSound=False,agentAttentionTaskbar=False,showBookmarksBar=False,
                    dock={"width":options.dock},autoApproveReadonly=True,permissions={"mode":"balanced"},
                    directApi=dict(baseUrl="https://api.openai.com/v1" if options.live else origin+"/v1",
                        model=options.model if options.live else "fixture",apiKey=""))
        tabs=[dict(url=f"{origin}/homes/{i}",title="Havnhus") for i in range(3)]
        if studio:
            tabs.insert(0,dict(url=origin+"/kinetic-studio/?new=1",title="Kinetic Studio"))
        tabs.append(dict(url=native.CANVAS,title="Ternlet Canvas"))
        native.write(profile/"settings.json",config)
        native.write(profile/"session.json",dict(activeIndex=0,tabs=tabs))
    env=os.environ.copy()
    for key in ("ANTHROPIC_API_KEY","GEMINI_API_KEY","WEBVIEW2_USER_DATA_FOLDER",
                "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER","WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER"):
        env.pop(key,None)
    if not options.live:
        env.pop("OPENAI_API_KEY",None)
    env.update(LOCALAPPDATA=str(directory),APPDATA=str(directory),RUST_LOG="warn",
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"')
    try:
        if prepare is not None:
            assert not options.resume and not options.live
            prepare(profile,origin)
        with (directory/"app.log").open("ab") as log:
            started=time.monotonic()
            server.launched=started
            proc=subprocess.Popen([str(program)],cwd=directory,env=env,stdout=log,stderr=log,
                                  creationflags=subprocess.CREATE_NO_WINDOW)
        native.write(metadata,dict(pid=proc.pid,started=native.psutil.Process(proc.pid).create_time()))
        ui=Desktop(options.name)
        hwnd_ms=(time.monotonic()-started)*1000
        print("Time to HWND",round(hwnd_ms),flush=True)
        try:
            ui.resize_to(1360,848)
            if not studio and not server.home_loaded.wait(20):
                raise RuntimeError("The home fixture never loaded")
            time.sleep(1.7)
            ui.snap("latest")
            print("Fixture",origin,flush=True)
            if exercise:
                exercise(ui,server,hwnd_ms)
            else:
                proc.wait()
        finally:
            if exercise and proc.poll() is None:
                try:
                    ui.snap("latest")
                except OSError as exc:
                    print("Final screenshot failed:", exc,flush=True)
                finally:
                    if proc.poll() is None:
                        ui.post(wc.WM_CLOSE)
                        proc.wait(timeout=30)
        if proc.returncode:
            raise RuntimeError(f"Browser exited with {proc.returncode}")
    finally:
        server.shutdown()
        server.server_close()


def web_click(ui,x,y,right=False,text=None,settle=True):
    """Address the one visible renderer under this logical point in the copied browser."""
    ui.verify(ui.hwnd)
    pt=gui.ClientToScreen(ui.hwnd,ui.xy(x,y))
    children={p.pid for p in ui.process.children(recursive=True) if p.name()=='msedgewebview2.exe'}
    matches=[]
    def find(hwnd,_):
        if gui.IsWindowVisible(hwnd) and gui.GetClassName(hwnd)=='Chrome_RenderWidgetHostHWND':
            l,t,r,b=gui.GetWindowRect(hwnd)
            if l<=pt[0]<r and t<=pt[1]<b and native.wp.GetWindowThreadProcessId(hwnd)[1] in children:
                matches.append(hwnd)
    gui.EnumChildWindows(ui.hwnd,find,None)
    if len(matches)!=1:
        raise RuntimeError("No unique renderer at that point in the disposable browser")
    hwnd=matches[0]
    coord=native.win32api.MAKELONG(*gui.ScreenToClient(hwnd,pt))
    down,up,button=(wc.WM_RBUTTONDOWN,wc.WM_RBUTTONUP,wc.MK_RBUTTON) if right else (wc.WM_LBUTTONDOWN,wc.WM_LBUTTONUP,wc.MK_LBUTTON)
    for msg,flags in ((wc.WM_MOUSEMOVE,0),(down,button),(up,0)):
        ui.verify(ui.hwnd)
        if not gui.IsChild(ui.hwnd,hwnd) or native.wp.GetWindowThreadProcessId(hwnd)[1] not in children:
            raise RuntimeError("Renderer changed")
        stamp=time.perf_counter()
        gui.PostMessage(hwnd,msg,flags,coord)
        if msg!=up:
            time.sleep(.07)
    if not settle:
        return stamp
    time.sleep(.07)
    time.sleep(.32)
    if text:
        for ch in text:
            ui.verify(ui.hwnd)
            if not gui.IsChild(ui.hwnd,hwnd) or native.wp.GetWindowThreadProcessId(hwnd)[1] not in children:
                raise RuntimeError("Renderer changed")
            gui.PostMessage(hwnd,wc.WM_CHAR,ord(ch),1)
            time.sleep(.025)
        time.sleep(.18)

def drive(name,commands):
    ui=Desktop(name)
    for command in commands:
        if command in PROMPTS:
            ui.command("text "+PROMPTS[command])
            ui.command("key return")
        elif command.startswith("webtext "):
            _,x,y,text=command.split(" ",3)
            web_click(ui,int(x),int(y),text=text)
        elif command.startswith(("web ","menu ")):
            op,x,y=command.split()
            web_click(ui,int(x),int(y),op=="menu")
        elif command=="tree":
            def show(hwnd,_):
                if gui.IsWindowVisible(hwnd):
                    print(hwnd,gui.GetClassName(hwnd),gui.GetWindowRect(hwnd),native.wp.GetWindowThreadProcessId(hwnd)[1])
            gui.EnumChildWindows(ui.hwnd,show,None)
        elif command=="close":
            ui.post(wc.WM_CLOSE)
            break
        elif command.startswith("drag "):
            x,y,a,b=map(int,command.split()[1:])
            ui.drag(*ui.xy(x,y),*ui.xy(a,b))
        else:
            ui.command(command)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("name")
    p.add_argument("commands",nargs="*")
    for flag in ["launch","resume","baseline","release","dark","live","offline"]:
        p.add_argument("--"+flag,action="store_true")
    p.add_argument("--dock",type=int,default=452)
    p.add_argument("--studio",type=Path)
    p.add_argument("--model",default="gpt-4.1")
    opt=p.parse_args()
    if opt.launch:
        launch(opt)
    else:
        drive(opt.name,opt.commands)
