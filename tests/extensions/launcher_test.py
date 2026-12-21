"""Optional PID-scoped check used only by demo.py --smoke."""
import subprocess
import time
from acceptance import Session
from desktop import Desktop, native, wc


def verify(name,root,exe,env,log,server):
    assert native.folder(name)==root and exe==root/"ternlet.exe"
    assert not any(key.endswith("_API_KEY") for key in env)
    proc=subprocess.Popen([str(exe)],cwd=root,env=env,stdout=log,stderr=log,
                          creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        native.write(root/"instance.json",dict(pid=proc.pid,started=native.psutil.Process(proc.pid).create_time()))
        ui=Desktop(name)
        ui.resize_to(1360,848)
        assert server.home_loaded.wait(20)
        time.sleep(2)
        s=Session(ui)
        s.shot("entry")
        assert not s.records() and not server.serial
        package=native.read(root/"packages"/"property.ternlet.json")
        assert package["manifest"]["scope"]==server.origin+"/homes"
        if server.scripted:
            s.click(1057,687)
            ui.command("text property")
            s.click(1322,749)
            native.wait(lambda:any(x.get("complete") and x["scenario"]=="property" for x in s.log()),35)
            s.wait_for_advisor()
            s.review(1152,562)
            s.wait_for_advisor()
            s.shot("installed")
            assert s.record("Property Advisor")["enabled"]
        else:
            assert not server.serial
        ui.snap("latest")
    finally:
        if proc.poll() is None:
            if "ui" in locals():
                ui.post(wc.WM_CLOSE)
            else:
                proc.terminate()
            proc.wait(timeout=30)
    assert proc.returncode==0
    print("PASS launcher",name,flush=True)
    return 0
