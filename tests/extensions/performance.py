"""Matched native release comparison using only disposable profiles and input.
See README for caveats and reproduction. No hooks inside the measured builds.
"""
import argparse
import json
import statistics
import time
from pathlib import Path
from acceptance import Session, options
from desktop import REPO, launch, native, wc, web_click
from frames import Frames, changed

now = time.perf_counter
GREEN = (7,87,79)
DATA = {}


def add(label, value):
    DATA.setdefault(label,[]).append(round(value,2))
    print(label, round(value,2), flush=True)


def click(ui,x,y):
    pt = ui.xy(x,y)
    ui.move(*pt)
    time.sleep(.075)
    ui.post(wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, ui.point(*pt))
    time.sleep(.08)
    start = now()
    ui.post(wc.WM_LBUTTONUP, 0, ui.point(*pt))
    return start


def idle(ui,label):
    def stats():
        cpu = rss = children = 0
        for proc in [ui.process]+ui.process.children(recursive=True):
            try:
                cpu += sum(proc.cpu_times()[:2])
                rss += proc.memory_info().rss
                children += 1
            except native.psutil.Error:
                pass
        return cpu,rss/2**20,children
    time.sleep(.6)
    cpu,_,_ = stats()
    start = now()
    time.sleep(2.5)
    after,rss,n = stats()
    add(label+'.main_mib',ui.process.memory_info().rss/2**20)
    add(label+'.tree_mib',rss)
    add(label+'.processes',n)
    add(label+'.cpu_pct_one_core',100*max(after-cpu,0)/(now()-start))


def startup(server,hwnd_ms,label):
    add(label+'.window_ms',hwnd_ms)
    add(label+'.site_script_ms',1000*(server.home_first-server.launched))


def switches(ui,label,cycles=2,connected=False):
    # Measure tab-to-page and, separately, tab-to-correct companion. True
    # targets are the two fixture sky colors and previously captured labels.
    with Frames(ui) as screen:
        labels = {}
        region = (939,181,1145,225)
        if connected:
            labels[0] = screen.capture().crop(region)
        for i in range(cycles*2):
            target = int(i%2==0)
            start = click(ui,348 if target else 115,16)
            def loaded(frame):
                r,g,b = frame.rgb(191,169)
                return (r>222 and g<222) if target else (b-r>35 and r<180)
            page = screen.until(loaded,"the other property")
            add(label+'.tab_ms',1000*(page-start))
            if connected and target in labels:
                def correct(frame):
                    return frame.near(944,315,GREEN) and not changed(frame.crop(region),labels[target])
                end = screen.until(correct,"the corresponding panel")
                add(label+'.tab_and_panel_ms',1000*(end-start))
            time.sleep(.28)
            if connected and target not in labels:
                labels[target] = screen.capture().crop(region)
                assert changed(labels[0],labels[1]), "Address did not change"


def drag(ui):
    # Latency from the last drag event to the content at its new position.
    # Start with a small movement to engage the dock drag. Leave the final
    # 56 logical pixels as one measurable step.
    with Frames(ui) as screen:
        for i in range(4):
            wider = i%2==0
            x,other = (911,824) if wider else (827,908)
            y = 432
            pt = ui.xy(x,y)
            ui.move(*pt)
            time.sleep(.09)
            ui.post(wc.WM_LBUTTONDOWN,wc.MK_LBUTTON,ui.point(*pt))
            time.sleep(.09)
            for delta in [6,14,28]:
                ui.move(*ui.xy(x+(-delta if wider else delta),y),down=True)
                time.sleep(.07)
            end = ui.xy(other,y)
            start = now()
            ui.move(*end,down=True)
            ui.post(wc.WM_LBUTTONUP,0,ui.point(*end))
            stamp = screen.until(lambda f:f.near(869,315,GREEN)==wider,"resized companion")
            add('open.resize_ms',1000*(stamp-start))
            time.sleep(.32)


def update(ui,label,point=(106,908),metric="live_change_ms"):
    region=(957,291,1074,330)
    with Frames(ui) as frames:
        before=frames.capture().crop(region)
        start=web_click(ui,*point,settle=False)
        stamp=frames.until(lambda f:changed(before,f.crop(region)), "updated loan amount")
        add(label+'.'+metric,1000*(stamp-start))


def install(ui,server,hwnd_ms):
    s=Session(ui)
    s.ask("property")
    s.review(1152,562)
    s.wait_for_advisor()
    assert s.record("Property Advisor")["enabled"]


def activities(ui,server,hwnd_ms):
    assert server.serial==0
    s=Session(ui)
    with Frames(ui) as frames:
        for _ in range(4):
            start=click(ui,1144,54)
            end=frames.until(lambda f:f.near(944,315,GREEN),"monthly estimate")
            add('open.start_ms',1000*(end-start))
            time.sleep(.32)
            start=click(ui,1340,97)
            end=frames.until(lambda f:not f.near(944,315,GREEN),"companion gone")
            add('open.close_ms',1000*(end-start))
            time.sleep(.5)
    s.click(1144,54)
    s.wait_for_advisor()
    time.sleep(.45)
    idle(ui,'open')
    switches(ui,'open',cycles=3,connected=True)
    s.shot("before-resize")
    drag(ui)
    s.shot("after-resize")
    ui.command("resize 1360 1060")
    update(ui,"open")
    update(ui,"open",(1110,499),"slider_ms")
    # Start a real Direct API tool turn on the second tab.
    s.click(349,16)
    time.sleep(.55)
    s.click(1284,97)
    s.submit("working",907)
    native.wait(lambda:server.serial>=2,10)
    calls=server.serial
    update(ui,"during_turn")
    update(ui,"during_turn",(1170,499),"slider_ms")
    assert 2<=calls<8
    assert server.serial<8, "The agent had already completed during the measurements"
    native.wait(lambda:any(x.get("scenario")=="working" and x.get("complete") for x in s.log()),20)
    assert server.serial>=8
    time.sleep(.8)
    s.click(115,16)
    time.sleep(.6)
    ui.command("resize 1360 848")
    s.ask("workspace")
    s.review(1150,508)
    s.wait_for_workspaces()
    assert len([r for r in s.records() if r["enabled"]])==2


def failure(ui,server,hwnd_ms):
    s=Session(ui)
    report=s.ask("error")
    assert report["diagnostics"]
    idle(ui,'error')
    switches(ui,"error")
    s.click(1340,97)
    s.shot("after-error")
    # The loaded draft is still inspectable, and a fresh one can run.
    s.ask("property")
    s.wait_for_advisor()


def run(args):
    results=native.folder(args.name+'-two')/('warm-start.json' if args.warm_start else 'performance.json')
    if args.warm_start and not results.with_name('performance.json').is_file():
        raise ValueError('Run the full comparison first with this test name.')
    def one(name,exercise,baseline=False,resume=False):
        conf=options(args.name+'-'+name,not args.debug,baseline=baseline,resume=resume)
        launch(conf,exercise)
        if DATA:
            native.write(results,DATA)

    def comparison(label,number):
        def observe(ui,server,hwnd_ms):
            assert sum(bool(r['enabled']) for r in Session(ui).records())=={'one':1,'two':2}.get(label,0)
            startup(server,hwnd_ms,label)
            if not args.warm_start:
                idle(ui,label)
                switches(ui,label)
            assert server.serial==0
        one(label,observe,baseline=label=='base',resume=args.warm_start or number>0 or label in ('one','two'))

    if not args.warm_start:
        one("one",install)
        one("two",install)
        one("two",activities,resume=True)
        one("failure",failure)
    for i in range(args.rounds):
        names=['base','empty','one','two']
        if args.warm_start:
            # Balance each position across a group of four launches per build.
            orders=[[0,1,3,2],[1,2,0,3],[2,3,1,0],[3,0,2,1]]
            order=[names[j] for j in orders[i%4]]
        else:
            order=names if i%2==0 else names[::-1]
        for label in order:
            comparison(label,i)
    print("Medians",json.dumps({k:round(statistics.median(v),1) for k,v in DATA.items()},indent=2))


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("name")
    p.add_argument("--rounds",type=int,default=3)
    p.add_argument("--warm-start",action="store_true",help="Repeat startup only on the four prepared profiles.")
    p.add_argument("--debug",action="store_true")
    args=p.parse_args()
    run(args)
