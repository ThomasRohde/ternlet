"""Run one native workload at a time, alternating build order between rounds."""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import time

import psutil

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
OUT = REPO / "target/permission-runs"

# The high-payload cases have fresh, fully inspectable live cards. A saved
# transcript intentionally never contains raw arguments or tool results.
CASES = {
    "empty": "idle",
    "152": "idle --entries 152",
    "250": "read --entries 148 --calls 100 --parts 64 --compare-drawer --period 18",
    "500": "idle --entries 500",
    "1000": "idle --entries 1000",
    "stream": "stream --entries 152 --seconds 10",
    "long": "stream --entries 152 --seconds 32",
    "reading-input": "reading-input --entries 152 --seconds 32",
    "reads": "read --calls 180 --parts 64 --period 24",
    "edits": "edit --entries 152 --calls 180 --parts 64 --period 24",
    "open": "read --drawer --entries 116 --calls 100 --parts 64 --period 18",
    "dense": "read --drawer --entries 116 --calls 200 --parts 64 --period 18",
    "settle": "settle --drawer --entries 116 --calls 100 --parts 64 --period 18",
    "studio": "studio --entries 152 --period 18",
    "studio-open": "studio --entries 116 --period 18 --drawer",
    "studio-controls": "studio-controls --entries 152",
    "reviews": "balanced --period 24",
    "trusted": "studio --period 18",
    "bike": "bike --keys 30",
    "background": "background --entries 250 --seconds 9",
    "two": "two --entries 152 --seconds 10 --calls 600",
    "three": "three --entries 152 --seconds 10 --calls 600",
    "browser": "browser --entries 152 --idle 4",
    "controls": "controls --entries 152 --seconds 26",
    "stop": "stop --entries 152 --drawer --hold 7",
    "review": "review --calls 5 --parts 3",
}
VERSIONS = {"v123": "v1.23.0", "v122": "v1.22.1"}
REVISIONS = {
    "f63ddffbd20c159d4d4b1635db66150ea8db10a7": "v1.23.0",
    "c6aa4ee5df65033b9808a626750b1634639b0795": "v1.22.1",
}


def launch(prefix, build, case, extra=()):
    if psutil.virtual_memory().available < 512 * 1024**2:
        raise RuntimeError("Low system memory, no additional app started")
    name = f"{prefix}-{build}-{case}"
    folder = OUT / name
    if (folder / "result.json").exists():
        raise FileExistsError(name)
    exe = REPO / "target/perf-build" / build / "ternlet.exe"
    source = exe.parent / "source.json"
    if source.is_file():
        version = REVISIONS.get(json.loads(source.read_text("utf-8"))["revision"], "candidate")
    else:
        version = VERSIONS.get(build.removesuffix("-public"), "candidate")
    args = [
        sys.executable,
        "-B",
        str(HERE / "bench.py"),
        name,
        str(exe),
        *CASES[case].split(),
        "--version",
        version,
        *extra,
    ]
    if build.endswith("-public"):
        args.append("--public")
    print("Starting", name, flush=True)
    subprocess.run(args, cwd=REPO, check=True)
    result = json.loads((folder / "result.json").read_text(encoding="utf-8-sig"))
    assert result["verification"]["exact_draft"]
    time.sleep(0.65)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("prefix")
    cli.add_argument("--builds", nargs="+", default=["v123", "candidate"])
    cli.add_argument("--cases", nargs="+", choices=list(CASES), default=list(CASES))
    cli.add_argument("--rounds", type=int, default=2)
    cli.add_argument("--keys", type=int)
    cli.add_argument("--snap", action="store_true")
    cli.add_argument("--resume", action="store_true", help="Skip completed runs after an interruption")
    cli.add_argument("--glyphs", action="store_true")
    cli.add_argument("--plain", action="store_true", help="Use an uninstrumented binary")
    args = cli.parse_args()
    extra = ["--keys", str(args.keys)] if args.keys is not None else []
    if args.snap:
        extra.append("--snap")
    if args.glyphs:
        extra.append("--glyphs")
    if args.plain:
        extra.append("--no-trace")
    for r in range(args.rounds):
        for case in args.cases:
            for build in args.builds[:: 1 if r % 2 == 0 else -1]:
                if (
                    args.resume
                    and (OUT / f"{args.prefix}{r + 1}-{build}-{case}" / "result.json").exists()
                ):
                    continue
                launch(f"{args.prefix}{r + 1}", build, case, extra)
