"""python -B tests/performance/orbits_test.py — synthetic captures only."""

import json
from pathlib import Path
import tempfile
import unittest

import orbits
from metrics import MS


def trial(name="spin1-v123-detail", build="v123", *, steps=False):
    cfg = dict.fromkeys(orbits.MODE, False)
    cfg.update(
        name=name,
        build=build,
        work="detail",
        quick=True,
        seconds=2,
        native_mouse=True,
        steps=steps,
        plain=False,
        refocus_first=False,
        drawer=build != "chrome",
    )
    geometry = dict(adapter="same gpu", scale=1.5, backing=[609, 724])
    scene = dict(
        solids=97,
        motions=9,
        triangles=23424,
        muted=True,
        transport="test-registrar" if build == "chrome" else "ternlet",
    )
    job = dict(state="complete", verified=71, started_ns=1000 * MS, finished_ns=2000 * MS)
    blocks = {}
    for key, start, end in [("baseline", 0, 900), ("work", 1000, 2000), ("post", 2000, 4000)]:
        # A future WGC timestamp on the second change must not put its
        # completed readback on the other side of the half-second boundary.
        frames = [
            dict(observed_ns=(start + t) * MS, frame_ns=(start + t + 10) * MS, changed=20)
            for t in (40, 495, 550)
        ]
        stats = dict(
            sent=3,
            delivered=3,
            callbacks=2,
            presentation_changes=3,
            missing=0,
            noisy=1,
            visible_samples_ms=[30, 45],
        )
        if key == "post":
            stats["first_half_second"] = dict(
                stats, sent=2, delivered=2, callbacks=1, presentation_changes=2, visible_samples_ms=[30]
            )
        blocks[key] = dict(start_ns=start * MS, end_ns=end * MS, frames=frames, stats=stats)
        blocks[key]["sent"] = [(start + t) * MS for t in (10, 15, 500)]
        # Work and post share a single uninterrupted physical drag.
        if key != "post":
            drag = blocks[key]
            record = drag["events"] = dict(raf=[], moves=[], tasks=[], resolution=[[start, 609, 724]])
            drag.update(path=[], offset=dict(offset_ns=0, half_round_trip_ms=0.15))
        record["raf"].extend([[start + t, start + t] for t in (20, 40, 80, 600, 640)])
        record["moves"].extend(
            [
                [start + 20, [[start + 10, 100, 8], [start + 15, 110, 8]]],
                [start + 502, [[start + 500, 140, 8]]],
            ]
        )
        drag["path"].extend([[(start + t) * MS, x, 8] for t, x in [(10, 100), (15, 110), (500, 140)]])
    return dict(
        config=cfg,
        geometry=geometry,
        scene=scene,
        workload=job,
        blocks=blocks,
        browser="test",
        load=[dict(at=300 * MS, foreground=True)],
    )


class Orbits(unittest.TestCase):
    def write(self, root, run):
        dest = root / run["config"]["name"]
        dest.mkdir(exist_ok=True)
        (dest / "rotation.json").write_text(json.dumps(run), encoding="utf-8")

    def test_pool_samples_without_crossing_drags_or_averaging_percentiles(self):
        row = orbits.samples(trial(), "baseline")
        extra = (1, dict(sent=1, delivered=1, callbacks=1), dict(issued_to_handler_ms=[40]))
        result = orbits.pool([row, extra])
        self.assertEqual(result["counts"]["delivered"], 4)
        self.assertEqual(result["counts"]["callbacks"], 3)
        latency = result["metrics"]["issued_to_handler_ms"]
        self.assertEqual((latency["n"], latency["median"]), (4, 7.5))
        self.assertNotIn("p95", latency)
        paired = orbits.pool([row, row])
        self.assertEqual(paired["metrics"]["raf_ms"]["n"], 8)
        self.assertEqual(paired["metrics"]["change_gap_ms"]["n"], 4)

    def test_recovery_uses_posted_moves_and_observed_changes(self):
        run = trial(steps=True)
        seconds, counts, raw = orbits.samples(run, "post", first=True)
        self.assertEqual(seconds, 0.5)
        self.assertEqual((counts["sent"], counts["callbacks"], counts["noisy"]), (2, 1, 1))
        self.assertEqual(raw["issued_to_handler_ms"], [10, 5])
        self.assertEqual(raw["visible_ms"], [30])
        self.assertEqual(raw["change_gap_ms"], [455])
        self.assertEqual(raw["first_changed_readback_ms"], [40])
        self.assertEqual(raw["raf_ms"], [20, 40])
        self.assertEqual(raw["first_raf_ms"], [20])
        self.assertEqual(orbits.samples(run, "post")[2]["visible_ms"], [30, 45])

    def test_only_equivalent_hosts_and_complete_runs(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.write(root, trial())
            self.write(root, trial("spin1-chrome-detail", "chrome"))
            args = root, ["spin1"], ["v123", "chrome"], "detail"
            report = orbits.load_case(*args)
            self.assertEqual(set(report["phases"]), {"baseline", "work", "post", "post_500ms"})
            self.assertIn("post_500ms", "\n".join(orbits.table(report)))
            for key, patch in [
                ("geometry", dict(adapter="other")),
                ("config", dict(native_mouse=False)),
                ("config", dict(gc=True)),
                ("config", dict(no_capture=True)),
                ("workload", dict(verified=70)),
                ("workload", dict(finished_ns=2050 * MS)),
            ]:
                with self.subTest(patch=patch), self.assertRaises(ValueError):
                    other = trial("spin1-chrome-detail", "chrome")
                    other[key].update(patch)
                    self.write(root, other)
                    orbits.load_case(*args)

    def test_actual_size_and_focus_during_drag(self):
        run = trial()
        run["blocks"]["work"]["events"]["resolution"].append([2600, 420, 480])
        orbits.samples(run, "post", first=True)
        with self.assertRaisesRegex(ValueError, "resolution"):
            orbits.samples(run, "post")
        run["load"][0]["foreground"] = False
        with self.assertRaisesRegex(ValueError, "foreground"):
            orbits.samples(run, "baseline")

    def test_move_before_cutoff_with_response_after_cutoff(self):
        run = trial(steps=True)
        blocks = run["blocks"]
        drag, post = blocks["work"], blocks["post"]
        post["sent"] = [t * MS for t in (2100, 2495, 2695)]
        drag["path"][-3:] = [[t, x, 8] for t, x in zip(post["sent"], (100, 110, 140))]
        drag["events"]["moves"][-2:] = [
            [t + 8, [[t, x, 8]]] for t, x in [(2100, 100), (2495, 110), (2695, 140)]
        ]
        post["frames"] = [
            dict(observed_ns=t * MS, frame_ns=(t + 10) * MS, changed=20) for t in (2130, 2523, 2725)
        ]
        post["stats"]["first_half_second"].update(
            missing=1, noisy=0, callbacks=2, presentation_changes=1
        )
        _, counts, raw = orbits.samples(run, "post", first=True)
        self.assertEqual((counts["crossing"], counts["missing"]), (1, 0))
        self.assertEqual(raw["visible_ms"], [30, 28])
        post["frames"].pop(1)
        _, counts, raw = orbits.samples(run, "post", first=True)
        self.assertEqual((counts["crossing"], counts["missing"]), (0, 1))
        self.assertEqual(raw["visible_ms"], [30])


if __name__ == "__main__":
    unittest.main()
