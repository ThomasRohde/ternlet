"""Bundle the reader and optionally prepare a separate, unapproved preview profile."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import shutil
import uuid

SOURCE = Path(__file__).resolve().parent


def read(name):
    return (SOURCE / name).read_text(encoding="utf-8")


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x", encoding="utf-8") as file:
        json.dump(value, file, ensure_ascii=False, indent=2)


def tool(name, description, properties, required):
    return dict(name=name, description=description,
                inputSchema=dict(type="object", properties=properties, required=required),
                annotations=dict(readOnlyHint=True, destructiveHint=False),
                code=read(name + ".js"))


def build(dest, browser=None):
    dest.mkdir(parents=True, exist_ok=False)
    manifest = json.loads(read("manifest.json"))
    package = dict(sdk=1, manifest=manifest,
                   files={k:read("panel." + k) for k in ("html","css","js")})
    write(dest / "HN-Reader.json", package)
    if not browser:
        return
    shutil.copyfile(browser, dest / "ternlet.exe")
    profile = dest / "Ternlet/Profiles/Default"
    write(profile / "settings.json", dict(restoreSession=True, edgeImportDismissed=True,
        darkMode=False, showBookmarksBar=False, dock=dict(width=452),
        autoUpdate=dict(autoCheck=False), permissions=dict(mode="balanced")))
    write(profile / "session.json", dict(activeIndex=0, tabs=[
        dict(title="Hacker News", url=manifest["scope"] + "/")]))
    stamp = datetime.now(timezone.utc).isoformat()
    tools = [
        tool("list_stories", "List stories on the current Hacker News page.", {}, []),
        tool("get_item", "Read the selected story and its public comments.", dict(
            id=dict(type="string", pattern="^[0-9]+$"), page=dict(type="integer"),
            max_chars=dict(type="integer"), max_comments=dict(type="integer")), ["id"])
    ]
    write(profile / "tools/sites/https_news.ycombinator.com.json", dict(
        origin=manifest["scope"], mode="useCustom", preferCustom=True, createdBy="HN Reader example",
        createdAt=stamp, updatedAt=stamp, tools=tools))
    key = str(uuid.uuid4())
    write(profile / "extensions" / (key + ".json"), dict(
        id=key, revision=1, installed=None, draft=dict(revision=1, package=package),
        history=[], enabled=False, grant=None, retained=None, data_version=None))
    (dest / "Try HN Reader.cmd").write_text(
        '@echo off\nsetlocal\nset "LOCALAPPDATA=%~dp0."\nset "APPDATA=%~dp0."\n'
        'set "WEBVIEW2_USER_DATA_FOLDER="\n'
        'start "" /D "%~dp0." "%~dp0ternlet.exe"\n', encoding="ascii")
    shutil.copyfile(SOURCE / "README.md", dest / "README.md")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    build(args.destination, args.browser)
