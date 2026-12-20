"""Comparison correctness is deterministic. Absolute latency depends on the machine."""

import json
from pathlib import Path
import tempfile
import unittest

import compare


class PairedRuns(unittest.TestCase):
    def write(self, root, name, values, entries=152, verified=71, sha="123"):
        row = dict(
            samples={"total": values},
            counts={"frame": 10},
            work_ms={"draw": 10.75},
            seconds=1,
            memory={"available_min": 3300},
        )
        folder = root / name
        folder.mkdir()
        (folder / "result.json").write_text(
            json.dumps(
                dict(
                    config=dict(case="studio", entries=entries, sha256=sha),
                    verification=dict(exact_draft=True),
                    workload=dict(verified=verified),
                    intervals=dict(active=row),
                )
            ),
            "utf-8",
        )

    def test_pool_raw_samples_not_averages_of_percentiles(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            self.write(root, "r1-v123-studio", [2, 3, 4, 5])
            self.write(root, "r2-v123-studio", [90])
            data = compare.load_case(root, ["r1", "r2"], ["v123"], "studio")
            phase = data["phases"]["active"]["v123"]
            self.assertEqual(4, phase["metrics"]["total"]["median"])
            self.assertEqual(90, phase["metrics"]["total"]["p99"])
            self.assertEqual(20, phase["counts"]["frame"])
            self.assertEqual(21.5, phase["work_ms"]["draw"])
            self.assertEqual(50, compare.delta(20, 10))

    def test_typing_checks_work_independently_of_machine_speed(self):
        counts = dict.fromkeys(compare.COUNTS, 0)
        counts.update(frame=1, char=20)
        row = dict(counts=counts, metrics={"total": {"median": 999}})
        group = {"1000": {"phases": {"typing": {"candidate": row}}}}
        compare.check_work(group, "candidate")
        for tag in ("row", "app_status", "preview_tool", "pretty", "build_current_report"):
            counts[tag] = 1
            with self.assertRaisesRegex(ValueError, tag):
                compare.check_work(group, "candidate")
            counts[tag] = 0
        counts["char"] = 0
        with self.assertRaisesRegex(ValueError, "instrumented"):
            compare.check_work(group, "candidate")

    def test_unmatched_inputs_or_binary_are_errors(self):
        for config in [dict(entries=500), dict(verified=0), dict(sha="different")]:
            with tempfile.TemporaryDirectory() as work, self.subTest(config=config):
                root = Path(work)
                self.write(root, "r1-v123-studio", [2, 3, 4, 5])
                self.write(root, "r2-v123-studio", [1], **config)
                with self.assertRaises(ValueError):
                    compare.load_case(root, ["r1", "r2"], ["v123"], "studio")
