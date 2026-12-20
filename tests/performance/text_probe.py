"""Separate Markdown parsing, text layout and multiline editor costs in a test build."""

import hashlib
import io
from pathlib import Path
import re
import shutil
import tarfile
import tomllib


def scope(source, method, label):
    bodies = list(re.finditer(r"\bfn " + method + r"\s*\([^{};]*\)[^{};]*\{", source))
    if len(bodies) != 1:
        raise ValueError(f"Expected one {method} in the selected implementation")
    i = bodies[0].end()
    return source[:i] + "\nlet _timing = " + label + ";\n" + source[i:]


def add_elements(path, marker, multiline):
    prefix, rest = path.read_text("utf-8").split(marker)
    impl, suffix = rest.split("\n}", 1)
    for method, name in (("request_layout", "layout"), ("prepaint", "prepaint"), ("paint", "paint")):
        if multiline:
            label = (
                f'self.state.read(cx).is_multi_line().then(|| crate::timing::span("multiline_{name}"))'
            )
        else:
            label = f'crate::timing::span("rich_{name}")'
        impl = scope(impl, method, label)
    path.write_text(prefix + marker + impl + "\n}" + suffix, "utf-8")


def install(dest, archive):
    # Extract the exact locked package into this private snapshot. The registry,
    # product source, Cargo features and normal timing builds stay untouched.
    packages = tomllib.loads((dest / "Cargo.lock").read_text("utf-8"))["package"]
    (package,) = [p for p in packages if p["name"] == "gpui-base"]
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != package["checksum"]:
        raise ValueError("Text probe needs the gpui-base archive matching this revision's Cargo.lock")
    root = "gpui-base-" + package["version"]
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as source:
        source.extractall(dest / "text-probe", filter="data")
    src = dest / "text-probe" / root / "src"
    shutil.copyfile(Path(__file__).with_name("text.rs"), src / "timing.rs")
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write("\n#[doc(hidden)]\npub mod timing;\n")
    state = src / "text/state.rs"
    timing = (
        "(format == TextViewFormat::Markdown).then(|| "
        'crate::timing::span(if options.append { "md_append" } else { "md_replace" }))'
    )
    state.write_text(scope(state.read_text("utf-8"), "parse_content", timing), "utf-8")
    add_elements(src / "text/text_view.rs", "impl Element for TextView {", False)
    add_elements(src / "input/base/element.rs", "Element for TextElement<M, R> {", True)
    with (dest / "Cargo.toml").open("a", encoding="utf-8") as f:
        f.write('\n[patch.crates-io]\ngpui-base = { path = "text-probe/' + root + '" }\n')
    probe = dest / "crates/app/src/perf.rs"
    before, after = probe.read_text("utf-8").split("gpui_kit::profiler::set_trace_enabled(true);")
    probe.write_text(
        before
        + "gpui_kit::profiler::set_trace_enabled(true);\n"
        + "let _ = gpui_kit::base::timing::SINK.set(|tag,a,b| emit(Sample(tag,a,b,0)));"
        + after,
        "utf-8",
    )
