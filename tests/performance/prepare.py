"""Build the same GPUI foreground-journal probe on historical and candidate source.

Everything, including the profiler-only dependency graph, stays in target.
An unknown hook must fail preparation rather than silently compare unmatched data.
"""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
OUT = REPO / "target" / "perf-build"
PATHS = ("Cargo.toml", "Cargo.lock", "crates", "fixtures", "site/canvas", "assets")
SPANS = {
    "browser": """render render_agent_panel render_tools_inspector render_tool_runner
        render_tool_result render_dock_drawer build_current_report switch_tab
        open_tab toggle_drawer snapshot_for sync_mcp_hub handle_mcp_command
        handle_host_event handle_bridge_message reconcile_tab_tools dispatch_mcp_tool_call
        finish_tool_invocation on_url_input_changed save_settings sync_taskbar_attention
        set_dark_mode toggle_tool_call_expanded""",
    "browser/provider": "handle_agent_event",
    "browser/lifecycle": "drive_agents stop_agent",
    "browser/transcript": "chat_snapshot flush_chat_history",
    "browser/overview": "toggle_agents_overview",
    "browser/local/attachments": "import stage",
    "browser/local/artifacts": "record_artifact",
    "webview_element": "paint",
}
PERMISSION_SPANS = {
    "browser/consent/manager": "app_status permission_button preview_tool",
    "browser/consent": "review",
    "permissions": "signature",
}


def once(code, old, new):
    if code.count(old) != 1:
        raise ValueError(f"Expected a single {old!r}, found {code.count(old)}")
    return code.replace(old, new)


def instrument(src):
    shutil.copy2(HERE / "trace.rs", src / "perf.rs")
    shutil.copy2(HERE / "allocations.rs", src / "allocations.rs")
    main = src / "main.rs"
    mod = '#[cfg(feature = "count-allocations")]\nmod allocations;\nmod perf;\nmod browser;'
    main.write_text(once(main.read_text("utf-8"), "mod browser;", mod), "utf-8")
    hooks = SPANS.copy()
    if (src / "browser/consent/manager.rs").exists():
        hooks.update(PERMISSION_SPANS)
    if (src / "browser/tool_result.rs").exists():
        hooks["browser/tool_result"] = "output"
    for module, methods in hooks.items():
        path = src / (module + ".rs")
        code = path.read_text("utf-8")
        for method in methods.split():
            label = "webview_paint" if module == "webview_element" else method
            # Match the entire signature, stopping at the first body delimiter.
            found = list(re.finditer(r"\bfn " + method + r"\s*\([^{};]*?\)\s*[^{};]*\{", code))
            if len(found) != 1:
                raise ValueError(f"{module}::{method}: {len(found)} matches")
            i = found[0].end()
            code = code[:i] + f'\nlet _perf_guard = crate::perf::span("{label}");\n' + code[i:]
        if module == "browser":
            at = "let settings_path = storage::settings_path_for_profile(&profile_name);"
            code = once(code, at, "crate::perf::start(window, cx);\n" + at)
            at = "let Some(entry) = app.agent().entries.get(ix)"
            marker = 'let _row = crate::perf::span("row");\n' + at
            transcript = src / "browser/transcript_view.rs"
            if transcript.is_file():
                transcript.write_text(once(transcript.read_text("utf-8"), at, marker), "utf-8")
            else:
                code = once(code, at, marker)
            at = "let args_pretty = arguments.as_ref().map(|v| {"
            marker = at + '\nlet _format = crate::perf::span("pretty");'
            cards = src / "browser/tool_card.rs"
            if cards.is_file():
                at = "serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())"
                marker = '{ let _format = crate::perf::span("pretty"); ' + at + " }"
                cards.write_text(once(cards.read_text("utf-8"), at, marker), "utf-8")
            else:
                code = once(code, at, marker)
            at = "Textarea::new(&self.agent().composer)"
            code = once(code, at, '{ let _c = crate::perf::span("composer"); ' + at + " }")
        if module == "browser/provider":
            at = "AgentEvent::TextDelta(delta) => {"
            code = once(code, at, at + '\ncrate::perf::mark("delta");')
        if module == "browser/tool_result":
            at = "let md = TextView::markdown("
            code = once(code, at, 'crate::perf::mark("result_document");\n' + at)
        if module == "browser/transcript":
            at = "storage::write_profile_file(path, serde_json::to_vec(self)?)"
            code = once(
                code,
                at,
                """let data = {
                let _encode = crate::perf::span("serialize");
                serde_json::to_vec(self)?
            };
            let _write = crate::perf::span("persist");
            storage::write_profile_file(path, data)""",
            )
        path.write_text(code, "utf-8")
    sessions = src / "browser/sessions.rs"
    sessions.write_text(
        once(
            sessions.read_text("utf-8"),
            "InputEvent::Change => app.schedule_chat_save(cx),",
            'InputEvent::Change => { crate::perf::mark("edit"); app.schedule_chat_save(cx) },',
        ),
        "utf-8",
    )


def prepare(label, ref, allocations=False, text_probe=None):
    if not re.fullmatch(r"[a-z0-9][a-z0-9_-]*", label):
        raise ValueError("Use a short alphanumeric build name")
    dest = OUT / label
    dest.mkdir(parents=True, exist_ok=False)
    if ref == "working":
        version = "working"
        for item in PATHS:
            p = REPO / item
            if p.is_file():
                shutil.copyfile(p, dest / item)
            else:
                shutil.copytree(
                    p,
                    dest / item,
                    ignore=shutil.ignore_patterns("target", "node_modules", ".git", "__pycache__"),
                )
    else:
        version = subprocess.check_output(
            ["git", "rev-parse", "--verify", "--end-of-options", ref + "^{commit}"], cwd=REPO, text=True
        ).strip()
        archive = dest / "source.zip"
        subprocess.run(
            ["git", "archive", "--format=zip", "-o", archive, version, "--", *PATHS],
            cwd=REPO,
            check=True,
        )
        with zipfile.ZipFile(archive) as z:
            z.extractall(dest)
        archive.unlink()
    cargo = dest / "crates/app/Cargo.toml"
    raw = once(cargo.read_text("utf-8"), "[package]", "[package]\nautobins = false")
    # Cargo can reuse one workspace's binary when a sibling snapshot of the
    # same package/version is under CARGO_TARGET_DIR. Isolate that fingerprint.
    raw += f'\n[[bin]]\nname = "ternlet-perf-{label}"\npath = "src/main.rs"\n'
    raw += "\n[features]\ncount-allocations = []\n"
    if allocations:
        raw += 'default = ["count-allocations"]\n'
    manifest = once(
        raw, "gpui-kit.workspace = true", 'gpui-kit = { workspace = true, features = ["profiler"] }'
    )
    cargo.write_text(
        once(manifest, '"Win32_System_Memory",', '"Win32_System_Memory", "Win32_System_Performance",'),
        "utf-8",
    )
    instrument(dest / "crates/app/src")
    if text_probe:
        import text_probe as parser_probe

        parser_probe.install(dest, text_probe)
    (dest / "source.json").write_text(
        json.dumps({"revision": version, "allocations": allocations, "text_probe": bool(text_probe)}),
        "utf-8",
    )
    return dest


def build(dest, jobs):
    # Reuse dependency artifacts, but never replace the normal evaluation binary.
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(REPO / "target")
    temp = REPO / "target/tmp"
    temp.mkdir(exist_ok=True)
    env.update(TEMP=str(temp), TMP=str(temp))
    binary = f"ternlet-perf-{dest.name}"
    args = ["cargo", "build", "--release", "--bin", binary, "--jobs", str(jobs)]
    subprocess.run(args, cwd=dest, env=env, check=True)
    shutil.copy2(REPO / "target/release" / (binary + ".exe"), dest / "ternlet.exe")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("label")
    cli.add_argument("ref", help="Git revision or working for a source snapshot including local edits")
    cli.add_argument("--prepare-only", action="store_true")
    cli.add_argument("--allocations", action="store_true", help="Separate Rust heap request pass")
    cli.add_argument("--text-probe", type=Path, help="Local gpui-base .crate for a separate parser pass")
    cli.add_argument("--jobs", type=int, default=3)
    args = cli.parse_args()
    folder = prepare(args.label, args.ref, args.allocations, args.text_probe)
    print(folder, flush=True)
    if not args.prepare_only:
        build(folder, args.jobs)
