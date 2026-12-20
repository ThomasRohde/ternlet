"""Pool matched phases across runs. No latency thresholds in shared CI."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
from statistics import median

import metrics

RUNS = Path(__file__).resolve().parents[2] / "target" / "permission-runs"
MATCH = (
    "case",
    "entries",
    "period",
    "keys",
    "parts",
    "calls",
    "seconds",
    "drawer",
    "compare_drawer",
    "dpi",
    "client",
    "glyphs",
    "paste",
    "snap",
    "hold",
    "idle",
)
COUNTS = (
    "over_budget",
    "invalidations",
    "row",
    "pretty",
    "preview_tool",
    "review",
    "build_current_report",
    "frame",
    "char",
    "edit",
    "missing",
    "noisy",
    "app_status",
    "render",
    "result_document",
    "delta",
    "switch_tab",
    "toggle_tool_call_expanded",
    "render_tools_inspector",
    "chat_snapshot",
    "serialize",
    "persist",
    "handle_agent_event",
    "render_agent_panel",
)
PEAK = (
    "host_rss_max",
    "host_private_max",
    "webview_rss_max",
    "webview_private_max",
    "agent_private_max",
    "pages_in_sec_max",
)
TYPICAL = (
    "host_pct_core",
    "webview_pct_core",
    "agent_pct_core",
    "cpu_pct",
    "pages_in_sec_median",
    "host_3d_median",
    "child_3d_median",
)


def pool(rows):
    samples = defaultdict(list)
    counts = Counter()
    costs = Counter()
    allocated = Counter()
    memory = defaultdict(list)
    for row in rows:
        for name, values in row["samples"].items():
            samples[name].extend(values)
        counts.update(row["counts"])
        costs.update(row["work_ms"])
        allocated.update(row.get("requested_bytes", {}))
        for name, value in row["memory"].items():
            if value is not None:
                memory[name].append(value)
    stats = {k: metrics.distribution(v) for k, v in samples.items() if v}
    footprint = {}
    for key in PEAK + TYPICAL + ("available_min",):
        if key in memory:
            reduce = max if key in PEAK else median if key in TYPICAL else min
            footprint[key] = round(reduce(memory[key]), 3)
    return dict(
        runs=len(rows),
        seconds=[r["seconds"] for r in rows],
        metrics=stats,
        counts={k: counts[k] for k in COUNTS},
        work_ms={k: round(v, 3) for k, v in costs.items()},
        memory=footprint,
        requested_bytes=dict(allocated),
    )


def load_case(root, prefixes, builds, case):
    phases = defaultdict(dict)
    identity = None
    hashes = {}
    verified = None
    for build in builds:
        rows = defaultdict(list)
        for prefix in prefixes:
            folder = root / f"{prefix}-{build}-{case}"
            run = json.loads((folder / "result.json").read_text(encoding="utf-8-sig"))
            config = run["config"]
            signature = [config.get(k) for k in MATCH]
            if identity is not None and signature != identity:
                raise ValueError(f"{folder.name}: unmatched workload or client")
            identity = signature
            if hashes.setdefault(build, config["sha256"]) != config["sha256"]:
                raise ValueError(f"{folder.name}: binary changed")
            count = run["workload"]["verified"]
            if verified is not None and count != verified:
                raise ValueError(f"{folder.name}: different verified update counts")
            verified = count
            if not run["verification"]["exact_draft"]:
                raise ValueError(f"{folder.name}: draft verification failed")
            for phase, data in run["intervals"].items():
                rows[phase].append(data)
        for phase, data in rows.items():
            if len(data) != len(prefixes):
                raise ValueError(f"Incomplete {phase} in {case}")
            phases[phase][build] = pool(data)
    if any(len(by_build) != len(builds) for by_build in phases.values()):
        raise ValueError(f"Unmatched phases for {case}")
    return dict(
        config=dict(zip(MATCH, identity)),
        binaries=hashes,
        verified_per_run=verified,
        phases=dict(phases),
    )


def delta(before, after):
    return round(100 * (before - after) / before, 1) if before else None


def table(cases, before, after, metric):
    yield f"### {metric} in milliseconds, {before} → {after}\n"
    yield "| Scenario | Median before | After | p95 before | After | p99 before | After | Median reduction | n before / after |"
    yield "|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    for case, data in cases.items():
        for phase, results in data["phases"].items():
            a, b = (results[k]["metrics"].get(metric) for k in (before, after))
            if not a or not b:
                continue
            improvement = delta(a["median"], b["median"])
            cells = [f"{case} / {phase}"]
            for quantile in ("median", "p95", "p99"):
                cells.extend(f"{d[quantile]:.2f}" for d in (a, b))
            cells.extend(
                ["–" if improvement is None else f"{improvement:+.1f}%", f"{a['n']} / {b['n']}"]
            )
            yield "| " + " | ".join(cells) + " |"


def check_work(groups, build):
    """For the standard closed-card cases, enforce work invariants, never timing."""
    for case, group in groups.items():
        if case not in ("152", "1000", "open", "dense", "250", "reads", "studio", "studio-open"):
            raise ValueError(f"{case} has no work contract")
        for phase in ("typing",) if case in ("152", "1000") else ("active", "after"):
            row = group["phases"][phase][build]
            counts = row["counts"]
            if not (counts["frame"] and counts["char"] and row["metrics"].get("total")):
                raise ValueError(f"{case}/{phase} requires an instrumented typing interval")
            forbidden = ["pretty", "build_current_report"]
            if phase == "typing":
                forbidden.append("row")
            if phase != "active":
                forbidden.extend(["app_status", "preview_tool"])
            for name in forbidden:
                if counts[name]:
                    raise ValueError(f"{case}/{phase} unexpectedly ran {name} {counts[name]} times")


def main(args):
    groups = {}
    for name in args.cases:
        groups[name] = load_case(args.root, args.prefixes, args.builds, name)
    first, last = args.builds[0], args.builds[-1]
    if args.check_work:
        check_work(groups, last)
    lines = []
    for metric in args.metrics:
        lines.extend(table(groups, first, last, metric))
        lines.append("")
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.with_suffix(".json").write_text(json.dumps(groups, indent=2) + "\n", "utf-8")
        args.out.with_suffix(".md").write_text("\n".join(lines), "utf-8")
    print("\n".join(lines))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("prefixes", nargs="+", help="Round names, for example paired1 paired2")
    cli.add_argument("--root", type=Path, default=RUNS)
    cli.add_argument("--builds", nargs="+", default=["v123", "candidate"])
    cli.add_argument("--cases", nargs="+", required=True)
    cli.add_argument("--metrics", nargs="+", default=["total", "frame"])
    cli.add_argument("--out", type=Path, help="Output basename for JSON plus Markdown")
    cli.add_argument("--check-work", action="store_true", help="Check last build against work contracts")
    main(cli.parse_args())
