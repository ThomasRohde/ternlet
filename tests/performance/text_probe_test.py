"""The optional instrumented library is always disposable and version-checked."""

from pathlib import Path
import tempfile
import unittest

import metrics
import text_probe


class TextProbe(unittest.TestCase):
    def test_requires_matching_package_before_extraction(self):
        with tempfile.TemporaryDirectory() as folder:
            dest = Path(folder)
            (dest / "Cargo.lock").write_text(
                '[[package]]\nname = "gpui-base"\nversion = "1.0.0"\nchecksum = "wrong"\n',
                encoding="utf-8",
            )
            archive = dest / "test.crate"
            archive.write_bytes(b"test")
            with self.assertRaisesRegex(ValueError, "Cargo.lock"):
                text_probe.install(dest, archive)
            self.assertFalse((dest / "text-probe").exists())

    def test_rejects_missing_or_ambiguous_probe(self):
        sample = "fn parse_content(value: &str) -> bool { true }"
        for code in ("", sample + "\n" + sample):
            with self.assertRaises(ValueError):
                text_probe.scope(code, "parse_content", "probe()")
        self.assertIn("let _timing = probe();", text_probe.scope(sample, "parse_content", "probe()"))

    def test_worker_and_foreground_spans_can_overlap(self):
        events = {
            "md_append": [(1_000_000, 3_000_000, ("0",))],
            "rich_layout": [(500_000, 1_500_000, ("0",))],
            "multiline_paint": [(2_000_000, 2_500_000, ("0",))],
        }
        result = metrics.interval(events, 0, 4_000_000)["metrics"]
        self.assertEqual(result["md_append"]["median"], 2)
        self.assertEqual(result["rich_layout"]["median"], 1)
        self.assertEqual(result["multiline_paint"]["median"], 0.5)
        self.assertNotIn("md_replace", result)
