"""Deterministic trace analysis tests. No Windows UI is needed."""

import tempfile
from pathlib import Path
import unittest
import metrics


class Analysis(unittest.TestCase):
    def trace(self, body):
        with tempfile.TemporaryDirectory() as folder:
            f = Path(folder) / "perf.csv"
            f.write_text(body, encoding="utf-8")
            return metrics.read_trace(f)

    def test_match_ignores_already_drawn_frame_and_matches_coalesced_edits(self):
        events = self.trace(
            "frame,500000,6000000,750000,5000000,0,1,1,1,1,16666667,0\n"
            "frame,7000000,9000000,8000000,8100000,1300000,2,3,4,19,16666667,0\n"
            "edit,2200000,2200000\nchar,2000000,2300000\n"
            "edit,1200000,1200000\nchar,1000000,1400000\n"
        )
        pairs = metrics.match(events, [750000, 1750000])
        self.assertEqual([p["frame"] for p in pairs], [1, 1])
        self.assertEqual([p["total"] for p in pairs], [8.25, 7.25])
        self.assertEqual([p["queue"] for p in pairs], [0.25, 0.25])
        summary = metrics.interval(events, 700000, 10000000, pairs)
        self.assertEqual(summary["counts"]["invalidations"], 19)
        self.assertEqual(summary["metrics"]["total"]["median"], 7.75)

    def test_rejects_lost_or_partial_data(self):
        with self.assertRaises(ValueError):
            self.trace("lost,0,0,1\n")
        with self.assertRaises(ValueError):
            metrics.match(self.trace("char,1,3\nedit,4,4\nframe,5,7,6,6,0,1,1,1,0,0,0\n"), [1])
        with self.assertRaises(ValueError):
            metrics.match(self.trace("frame,1,4,2,2,0,1,1,1,0,0,0\nchar,3,5\nedit,4,4\n"), [2])

    def test_tail_and_threshold(self):
        self.assertEqual(
            metrics.distribution(list(range(1, 102))),
            dict(n=101, median=51, p95=96, p99=100, maximum=101, over100=1),
        )

    def test_composed_response_requires_quiet_region_and_distinct_change(self):
        ms = metrics.MS
        frames = [
            dict(observed_ns=t * ms, frame_ns=(t + 12) * ms, changed=n)
            for t, n in [(0, 0), (110, 3), (130, 100), (240, 2), (390, 180), (420, 150)]
        ]
        result = metrics.visible_changes(frames, [100 * ms, 200 * ms, 300 * ms, 400 * ms], 500 * ms, 32)
        self.assertEqual(result, dict(values=[30.0, 90.0], missing=1, noisy=1))
        gated = metrics.visible_changes(
            frames, [100 * ms, 200 * ms, 300 * ms, 400 * ms], 500 * ms, 32, handlers=[140 * ms, 310 * ms]
        )
        self.assertEqual(gated, dict(values=[90.0], missing=1, noisy=2))


if __name__ == "__main__":
    unittest.main()
