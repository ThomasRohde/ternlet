"""Launch a private development copy of Ternlet without a driver or existing browser data."""
import argparse
import filecmp
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from fixture import REPO, Server, PROMPTS, package


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False), encoding="utf-8")


def example_packages(folder, origin):
    folder.mkdir(exist_ok=True)
    for name in ("property", "workspace", "studio"):
        write_json(folder/(name+".ternlet.json"), package(name,origin))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--agent",action="store_true",help="Use normal agent selection and browsing in a separate test profile.")
    parser.add_argument("--studio",type=Path,help="Local Kinetic Studio dist folder containing kinetic.svg.")
    parser.add_argument("--debug",action="store_true",help="Use the local debug build.")
    parser.add_argument("--smoke",metavar="NAME",help=argparse.SUPPRESS)
    options = parser.parse_args()
    base = REPO/"target"/"try-extensions"
    kind = "agent" if options.agent else "scripted"
    root = base/kind
    if options.smoke:
        from desktop import native
        base=native.OUT
        root=native.folder(options.smoke)
        if root.exists():
            sys.exit("Choose a fresh name for the launcher test.")
    profile = root/"Ternlet"/"Profiles"/"Default"
    if root.resolve().parent!=base.resolve() or not profile.resolve().is_relative_to(root.resolve()):
        sys.exit("Unexpected demo profile location.")
    source = REPO/"target"/("debug" if options.debug else "release")/"ternlet.exe"
    if not source.is_file():
        sys.exit("Build the browser first with cargo build --locked --release --bin ternlet")
    studio = options.studio or REPO/"target"/"kinetic-studio"/"dist"
    if not (studio/"kinetic.svg").is_file() or not (studio/"index.html").is_file():
        if options.studio:
            sys.exit("Choose a built Kinetic Studio dist folder.")
        studio = None
    if studio:
        studio = studio.resolve()
    profile.mkdir(parents=True,exist_ok=True)
    exe = root/"ternlet.exe"
    settings = profile/"settings.json"
    port = root/"port.txt"
    if settings.exists() and not port.exists():
        sys.exit("The original fixture port is missing. Keep the port file with this demo profile.")
    try:
        # Keep the application origin stable across restarts. An occupied port
        # means we cannot serve the previously authorized test site safely.
        server = Server(root,int(port.read_text()) if port.is_file() else 0,studio,scripted=not options.agent)
    except OSError:
        sys.exit("This demo's loopback address is already in use. Close the prior demo and retry.")
    try:
        if not port.is_file():
            port.write_text(str(server.server_port),encoding="ascii")
        origin = server.origin
        if not (exe.is_file() and filecmp.cmp(source,exe,shallow=False)):
            shutil.copy2(source,exe)
        example_packages(root/"packages",origin)
        if not settings.is_file():
            config = dict(restoreSession=True,darkMode=False,edgeImportDismissed=True,
                          autoUpdate=dict(autoCheck=False),showBookmarksBar=False,
                          agentAttentionSound=False,agentAttentionTaskbar=False,
                          dock=dict(width=452))
            if not options.agent:
                config.update(selectedAgent="directApi",autoApproveReadonly=True,
                              directApi=dict(model="fixture",baseUrl=origin+"/v1",apiKey=""))
            elif os.getenv("OPENAI_API_KEY"):
                config.update(selectedAgent="directApi",
                              directApi=dict(model="gpt-4.1",baseUrl="https://api.openai.com/v1",apiKey=""))
            tabs = [dict(title="Havnhus",url=origin+"/homes/"+str(i)) for i in range(3)]
            if studio:
                tabs.append(dict(title="Kinetic Studio",url=origin+"/kinetic-studio/?new=1"))
            tabs.append(dict(title="Canvas",url="https://canvas.ternlet.invalid/"))
            write_json(profile/"session.json",dict(activeIndex=0,tabs=tabs))
            write_json(settings,config)
        env = os.environ.copy()
        for key in list(env):
            if key.startswith("WEBVIEW2_") or ((options.smoke or not options.agent) and key.endswith("_API_KEY")):
                env.pop(key,None)
        env.update(LOCALAPPDATA=str(root),APPDATA=str(root))
        if not options.agent or options.smoke:
            env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"]='--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
        print("Ternlet Extensions   /   "+kind+" profile")
        print("Homes   "+origin+"/homes/0")
        if studio:
            print("Studio  "+origin+"/kinetic-studio/")
        print("Packages   "+str(root/"packages"))
        if options.agent:
            print("Use your preferred provider in the browser. Sending a prompt may use model tokens.")
            print(PROMPTS["live"])
        else:
            print("Local scripted provider. Send one of these words to Direct API.")
            for key in ["property","reader","renovation","repair","workspace"]+(["studio"] if studio else []):
                print("  "+key.ljust(13)+PROMPTS[key])
            print("For open-ended conversation launch Try-Extensions.cmd --agent")
        print("Leave this window open until the demo browser exits.",flush=True)
        with (root/"app.log").open("ab") as log:
            if options.smoke:
                from launcher_test import verify
                return verify(options.smoke,root,exe,env,log,server)
            return subprocess.call([str(exe)],cwd=root,env=env,stdout=log,stderr=log)
    finally:
        server.shutdown()
        server.server_close()


if __name__=="__main__":
    raise SystemExit(main())
