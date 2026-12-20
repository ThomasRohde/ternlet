"""Opt-in Windows verification. Always launch a new, isolated development copy.

Ternlet's profile, history and WebView data live below target/permission-runs.
No existing browser is driven. Only --live selects a real provider. That provider
uses its own normal credentials. Never submit private information in these tests.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "agent-files"))
from native import Desktop, native, wc

native.OUT = native.REPO / "target" / "permission-runs"
STUDIO = "https://thomasrohde.github.io/kinetic-studio/?new=1"
PROBE = ("Use only this tab's WebMCP tools. Call studio_describe with topic geometry once. "
         "Then call scene_inspect with detail summary once. If this is a fresh empty scene, "
         "call scene_apply once with one create command for a red cube, using the current "
         "projectId and revision. No other tools, shell, files, downloads or navigation. "
         "Reply briefly with the results.")


def launch(options):
    directory = native.folder(options.name)
    profile = native.profile(directory)
    directory.mkdir(parents=True, exist_ok=False)
    profile.mkdir(parents=True)
    source = native.REPO / "target" / "debug" / "ternlet.exe"
    if options.baseline:
        source = native.OUT / "baseline.exe"
    program = directory / "ternlet.exe"
    shutil.copy2(source, program)
    config = dict(restoreSession=True, darkMode=options.dark, edgeImportDismissed=True,
                  selectedAgent=options.live or "directApi",
                  autoUpdate=dict(autoCheck=False), approvalTimeoutSecs=600,
                  agentAttentionSound=False, agentAttentionTaskbar=False, showBookmarksBar=False,
                  dock={"width": options.dock}, autoApproveReadonly=options.mode != "ask")
    if not options.baseline:
        config["permissions"] = {"mode": options.mode}
    server = None
    tabs = [dict(url=STUDIO, title="Kinetic Studio")]
    domain = ", EXCLUDE thomasrohde.github.io"
    if options.bike:
        import kinetic
        assert kinetic.URL == STUDIO
        server = kinetic.start(directory / "model")
        base = server.base_url
    elif options.live == "directApi":
        if not os.environ.get("OPENAI_API_KEY"):
            raise ValueError("An existing account key is required")
        base = "https://api.openai.com/v1"
    else:
        base = "http://127.0.0.1:1/v1"
    if not options.live:
        assert base.startswith("http://127.0.0.1:")
    config["directApi"] = dict(baseUrl=base, model="gpt-4.1-mini" if options.live else "fixture", apiKey="")
    native.write(profile / "settings.json", config)
    native.write(profile / "session.json", dict(activeIndex=0, tabs=tabs))
    env = os.environ.copy()
    for key in ("ANTHROPIC_API_KEY", "GEMINI_API_KEY", "WEBVIEW2_USER_DATA_FOLDER",
                "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER"):
        env.pop(key, None)
    if options.live != "directApi":
        env.pop("OPENAI_API_KEY", None)
    env.update(LOCALAPPDATA=str(directory), APPDATA=str(directory), RUST_LOG="warn",
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=(
                   '--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1' + domain + '"'))
    try:
        with (directory / "app.log").open("wb") as log:
            proc = subprocess.Popen([str(program)], cwd=directory, env=env, stdout=log,
                                    stderr=log, creationflags=subprocess.CREATE_NO_WINDOW)
        native.write(directory / "instance.json",
                     dict(pid=proc.pid, started=native.psutil.Process(proc.pid).create_time()))
        ui = Desktop(options.name)
        ui.resize_to(1360, 848)
        time.sleep(2)
        ui.snap("latest")
        proc.wait()
        if proc.returncode:
            raise RuntimeError(f"Application exited with {proc.returncode}")
    finally:
        if server:
            server.shutdown()
            server.server_close()


def drive(name, commands):
    ui = Desktop(name)
    for command in commands:
        if command in ("probe", "bike"):
            if command == "bike":
                from kinetic import PROMPT
                prompt = PROMPT
            else:
                prompt = PROBE
            ui.command("click 1080 688")
            ui.command("text " + prompt)
            ui.command("key return")
        elif command == "close":
            ui.post(wc.WM_CLOSE)
            break
        elif command == "ctrl i" or command.split(" ")[0] in {"snap", "click", "key", "text", "wait", "resize",
                                        "wheel", "move", "info", "front", "right"}:
            ui.command(command)
        else:
            raise ValueError("Unknown desktop operation")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("commands", nargs="*")
    parser.add_argument("--launch", action="store_true")
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--dark", action="store_true")
    parser.add_argument("--mode", choices=["ask", "balanced", "trusted", "custom"], default="balanced")
    parser.add_argument("--dock", type=int, default=460)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--bike", action="store_true")
    source.add_argument("--live", choices=["antigravity", "openAiCodex", "claudeCode", "directApi"])
    args = parser.parse_args()
    if args.launch:
        launch(args)
    else:
        drive(args.name, args.commands or ["snap"])
