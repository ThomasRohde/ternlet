"""Pool matched rotation.json traces, keeping intervals inside individual drags.

Run these examples from the worktree root.

    python -B tests/performance/orbits.py spin1 spin2 --work detail
    python -B tests/performance/orbits.py step1 step2 --work tools --json
    python -B tests/performance/orbits.py spin1 spin2 --work stream
    python -B tests/performance/orbits.py spin1 --work detail --builds candidate edge

Each prefix identifies a round of <prefix>-<build>-<work>/rotation.json runs
under target/permission-runs. Use separate comparisons for animated and paused
runs, GC tracing, capture controls and different input methods. Chrome and
Edge execute the same page calls without Ternlet's host or an agent.
"""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path

import metrics
from metrics import MS

RUNS = Path(__file__).resolve().parents[2] / "target" / "permission-runs"
MODE = ("work", "seconds", "steps", "native_mouse", "no_capture", "background", "quick", "gc")
BROWSERS = ("chrome", "edge")


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def gaps(timestamps):
    return [(b - a) / MS for a, b in zip(timestamps, timestamps[1:])]


def crossing_response(blocks, post, cutoff, matched):
    """Only the last move can still be awaiting a response at a phase boundary."""
    after = blocks["post"]
    deadline = next((t for t in after["sent"] if t >= cutoff), after["end_ns"])
    frames = blocks["work"]["frames"] + after["frames"]
    handlers = [at for sent, at, _, _ in matched if sent == post]
    reply = metrics.visible_changes(frames, [post], deadline, 10, handlers=handlers)
    return [ms for ms in reply["values"] if post + round(ms * MS) >= cutoff]


def samples(run, phase, first=False):
    """The driver continues one drag through the final response and recovery."""
    block = run["blocks"][phase]
    drag = run["blocks"]["work"] if phase == "post" else block
    record, path, offset = drag["events"], drag["path"], drag["offset"]
    start, end = block["start_ns"], block["end_ns"]
    stats = block["stats"]
    if first:
        check(end - start >= 500 * MS, "Short post-response drag")
        end, stats = start + 500 * MS, stats["first_half_second"]

    def clock(t):
        return offset["offset_ns"] + round(t * MS)

    def inside(t):
        return start <= t < end

    # Ignore changes during setup. Require a known, constant actual drawing
    # buffer throughout the measured part, including any adaptive downscaling.
    sizes = [(clock(t), [w, h]) for t, w, h in record["resolution"]]
    active = [size for at, size in sizes if at <= start][-1:]
    check(
        active
        and all(
            size == run["geometry"]["backing"]
            for size in active + [s for at, s in sizes if start < at < end]
        ),
        f"{phase} changed resolution or has no initial backing size",
    )
    if not run["config"]["background"]:
        check(all(s["foreground"] for s in run["load"] if inside(s["at"])), f"{phase} lost foreground")

    posts = [at for at, _, _ in path if inside(at)]
    matched = [m for m in metrics.matched_moves(record, offset, path) if inside(m[0])]
    handlers = sorted({at for _, at, _, _ in matched})
    raf = [clock(t) for _, t in record["raf"] if inside(clock(t))]
    frames = [f for f in block["frames"] if inside(f["observed_ns"])]
    changes = [f for f in frames if f["changed"] >= 10]
    counts = dict(
        sent=len(posts),
        delivered=len(matched),
        callbacks=len(handlers),
        presentation_changes=len(changes),
    )
    check(all(value == stats[key] for key, value in counts.items()), f"Inconsistent {phase} trace")
    check(first or (posts and matched and raf), f"No usable {phase} input or animation callbacks")
    counts.update(raf=len(raf), captured=len(frames), missing=stats["missing"], noisy=stats["noisy"])
    # A long stall straddling the response boundary would otherwise vanish
    # from both sets of within-phase gaps. Retain the wait to each first event.
    raw = dict(
        clock_half_round_trip_ms=[offset["half_round_trip_ms"]],
        raf_ms=gaps(raf),
        change_gap_ms=gaps([f["frame_ns"] for f in changes]),
        first_raf_ms=[(t - start) / MS for t in raf[:1]],
        first_changed_readback_ms=[(f["observed_ns"] - start) / MS for f in changes[:1]],
        sent_gap_ms=gaps(posts),
        capture_gap_ms=gaps([f["frame_ns"] for f in frames]),
        issued_to_handler_ms=[(at - post) / MS for post, at, _, _ in matched if at >= post],
        dispatch_ms=[h - t for _, _, t, h in matched],
        long_tasks=[duration for t, duration in record["tasks"] if inside(clock(t))],
    )
    if run["config"]["steps"] and not run["config"]["no_capture"]:
        # The driver tested for noise before the first post, outside the
        # retained window. Preserve that decision and pool only accepted values.
        raw["visible_ms"] = stats["visible_samples_ms"]
        counts["crossing"] = 0
        if counts["missing"] and posts and (first or phase == "work"):
            extra = crossing_response(run["blocks"], posts[-1], end, matched)
            raw["visible_ms"] = raw["visible_ms"] + extra
            counts["crossing"] = len(extra)
            counts["missing"] -= len(extra)
        check(
            len(raw["visible_ms"]) + counts["missing"] + counts["noisy"] == len(posts),
            "Incomplete paused response samples",
        )
    return (end - start) / 1e9, counts, raw


def distribution(values):
    stats = metrics.distribution(values)
    # A short work phase or five paused steps cannot support every percentile.
    for q, minimum in (("p95", 20), ("p99", 100)):
        if len(values) < minimum:
            stats.pop(q, None)
    return {k: round(v, 1) if isinstance(v, float) else v for k, v in stats.items()}


def pool(drags):
    totals, series, seconds = Counter(), defaultdict(list), []
    for duration, counts, raw in drags:
        totals.update(counts)
        seconds.append(duration)
        for key, values in raw.items():
            series[key].extend(values)
    rates = {
        key: round(totals[key] / sum(seconds), 1)
        for key in ("sent", "callbacks", "raf", "presentation_changes")
    }
    return dict(
        seconds=[round(t, 3) for t in seconds],
        counts=dict(totals),
        per_second=rates,
        metrics={key: distribution(values) for key, values in series.items()},
    )


def signature(run):
    config, geom, scene, task = (run[k] for k in ("config", "geometry", "scene", "workload"))
    check(
        geom["adapter"] and len(geom["backing"]) == 2 and all(n > 0 for n in geom["backing"]),
        "Unknown adapter or canvas size",
    )
    check(scene["solids"] == 97 and scene["motions"] == 9 and scene["muted"], "Unexpected scene")
    check((scene["transport"] == "ternlet") == (config["build"] not in BROWSERS), "Unexpected host")
    check(
        task.get("phase", task.get("state")) == "complete" and task["verified"] > 0,
        "Incomplete workload",
    )
    if config["work"] != "stream":
        check(task["verified"] == 71, "Incomplete tool activity")
    blocks = run["blocks"]
    check(
        task["started_ns"]
        <= blocks["work"]["start_ns"]
        < task["finished_ns"]
        == blocks["work"]["end_ns"]
        == blocks["post"]["start_ns"],
        "Wrong active interval",
    )
    expected = (
        {"baseline", "work", "post"}
        if config["quick"]
        else {"baseline", "work", "post", "elapsed", "refocus"}
    )
    check(set(blocks) == expected, "Missing or unexpected phases")
    return dict(
        {key: config[key] for key in MODE},
        covered=config.get("covered", False),
        backing=geom["backing"],
        adapter=geom["adapter"],
        scale=geom["scale"],
        triangles=scene["triangles"],
        verified=task["verified"],
    )


def load_case(root, prefixes, builds, work):
    """Read each member exactly once. Never silently omit a missing or mismatched run."""
    check(
        prefixes and builds and len(set(prefixes)) == len(prefixes) and len(set(builds)) == len(builds),
        "Supply distinct rounds and builds",
    )
    phases, browsers, order = defaultdict(dict), {}, {}
    common = app_mode = None
    for build in builds:
        rows = defaultdict(list)
        for prefix in prefixes:
            name = f"{prefix}-{build}-{work}"
            try:
                run = json.loads((root / name / "rotation.json").read_text(encoding="utf-8-sig"))
                cfg = run["config"]
                check((cfg["name"], cfg["build"], cfg["work"]) == (name, build, work), "Wrong trial")
                mode = signature(run)
                if common is not None:
                    check(
                        mode == common, "Unmatched " + ", ".join(k for k in mode if mode[k] != common[k])
                    )
                common = mode
                if build not in BROWSERS:
                    app = {k: cfg[k] for k in ("drawer", "plain")}
                    check(
                        app_mode is None or app == app_mode,
                        "Different Ternlet drawer or instrumentation",
                    )
                    app_mode = app
                check(browsers.setdefault(build, run["browser"]) == run["browser"], "Browser changed")
                check(
                    order.setdefault(prefix, cfg["refocus_first"]) == cfg["refocus_first"],
                    "Different refocus order within round",
                )
                for phase in run["blocks"]:
                    rows[phase].append(samples(run, phase))
                rows["post_500ms"].append(samples(run, "post", first=True))
            except (KeyError, ValueError, TypeError) as error:
                raise ValueError(f"{name}: {error}") from error
        for phase, drags in rows.items():
            phases[phase][build] = pool(drags)
    return dict(config=common, app=app_mode, browsers=browsers, refocus_first=order, phases=dict(phases))


def table(result):
    cfg = result["config"]
    size = "×".join(map(str, cfg["backing"]))
    mode = "paused" if cfg["steps"] else "animated"
    method = "posted window messages" if cfg["native_mouse"] else "CDP"
    flags = [
        label
        for key, label in (
            ("gc", "GC tracing"),
            ("background", "background"),
            ("no_capture", "no capture"),
        )
        if cfg[key]
    ]
    yield ", ".join([cfg["work"], mode, method, *flags, size, cfg["adapter"]])
    yield "Times in ms show median / p95 / max. A dash means no data or fewer than 20 samples for p95."
    half_rtt = max(
        row["metrics"]["clock_half_round_trip_ms"]["maximum"]
        for builds in result["phases"].values()
        for row in builds.values()
    )
    yield f"The largest half round trip during host and page clock alignment was {half_rtt} ms."
    yield "rAF measures callback spacing. Changed frames count sampled window changes."
    yield "Callbacks are grouped by the issue time of matched moves, including coalesced inputs."
    if cfg["steps"] and not cfg["no_capture"]:
        yield "Paused readback measures time from a 5 Hz input to the first accepted window change."
        yield "Crossing responses arrived after the phase ended but before the next move."
    yield "The first 500 ms after the final fixture response are part of post."
    yield ""
    yield "| Phase | Build | Drag seconds | Sent / matched / callbacks | Issue to handler | rAF gap | Changed frames/s | Changed frame gap | Paused readback | Crossing / missing / noisy |"
    yield "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    for phase in ("baseline", "work", "post_500ms", "post", "elapsed", "refocus"):
        for build, row in result["phases"].get(phase, {}).items():
            counts = row["counts"]

            def cell(key):
                d = row["metrics"].get(key, {})
                return (
                    " / ".join(str(d.get(q, "-")) for q in ("median", "p95", "maximum"))
                    if d.get("n")
                    else "-"
                )

            secs = ", ".join(f"{n:.2f}" for n in row["seconds"])
            moves = " / ".join(str(counts[k]) for k in ("sent", "delivered", "callbacks"))
            rate = row["per_second"]["presentation_changes"] if not cfg["no_capture"] else "-"
            misses = (
                f"{counts['crossing']} / {counts['missing']} / {counts['noisy']}"
                if "visible_ms" in row["metrics"]
                else "-"
            )
            yield (
                "| "
                + " | ".join(
                    [
                        phase,
                        build,
                        secs,
                        moves,
                        cell("issued_to_handler_ms"),
                        cell("raf_ms"),
                        str(rate),
                        cell("change_gap_ms"),
                        cell("visible_ms"),
                        misses,
                    ]
                )
                + " |"
            )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    cli.add_argument("prefixes", nargs="+")
    cli.add_argument("--root", type=Path, default=RUNS)
    cli.add_argument("--builds", nargs="+")
    cli.add_argument("--work", choices=("tools", "detail", "stream"), default="detail")
    cli.add_argument(
        "--json", action="store_true", help="Print pooled counts, rates and distributions as JSON"
    )
    args = cli.parse_args()
    defaults = ["v123", "candidate"] + ([] if args.work == "stream" else ["chrome"])
    try:
        report = load_case(args.root, args.prefixes, args.builds or defaults, args.work)
    except (OSError, ValueError) as error:
        cli.error(str(error))
    print(json.dumps(report, indent=2) if args.json else "\n".join(table(report)))
