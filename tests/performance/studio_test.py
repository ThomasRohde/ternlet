"""Run python -B tests/performance/studio_test.py without a desktop or a provider."""

from contextlib import contextmanager
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

import studio
from kinetic_test import PROJECT, Studio, prompt  # Reuse the protocol's synthetic page.


class TestWorkload(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        roots = patch.object(studio, "RUNS", Path(scratch.name).resolve())
        roots.start()
        self.addCleanup(roots.stop)
        self.root = studio.RUNS / "disposable"
        self.model = self.root / "model"

    @contextmanager
    def workload(self, count=71):
        server = studio.start(self.model, count)
        try:
            yield server
        finally:
            server.shutdown()
            server.server_close()

    def test_matched_workloads_and_timings(self):
        for count, batches in [(11, [3, 1, 1, 2, 1, 1, 2, 0]), (71, [27, 1, 1, 38, 1, 1, 2, 0])]:
            self.model = self.root / str(count)
            with self.subTest(count=count), self.workload(count) as server:
                request, page = prompt(studio.URL), Studio()
                self.assertIsNone(server.snapshot()["started_ns"])
                for size in batches:
                    status, reply = server.exchange(request)
                    self.assertEqual(status, 200)
                    msg = reply["choices"][0]["message"]
                    calls = msg.get("tool_calls", [])
                    self.assertEqual(len(calls), size)
                    request["messages"].append(msg)
                    request["messages"].extend(page.execute(call) for call in calls)
                self.assertEqual(len(page.nodes), 97)
                self.assertEqual(msg["content"], studio.kinetic.DONE)
                status = server.snapshot()
                self.assertEqual(
                    (status["state"], status["verified"], status["revision"]), ("complete", count, 4)
                )
                self.assertEqual([x["index"] for x in status["exchanges"] if x["pending"]], [2, 3, 5, 6])
                times = [x[k] for x in status["exchanges"] for k in ("received_ns", "ready_ns")]
                self.assertEqual(len(times), 16)
                self.assertEqual(sorted(times), times)
                self.assertEqual((times[0], times[-1]), (status["started_ns"], status["finished_ns"]))
                status["exchanges"][0]["pending"] = "bad"
                self.assertIsNone(server.snapshot()["exchanges"][0]["pending"])
                with self.assertRaises(ValueError):
                    server.exchange(request)
                self.assertEqual(list(self.model.iterdir()), [])  # No file I/O during the run.
            evidence = (self.model / "summary.json").read_text()
            self.assertNotIn(PROJECT, evidence)
            self.assertNotIn(studio.PROMPT, evidence)
            self.assertEqual(json.loads(evidence), server.snapshot())

    def test_intermediate_failure_stops_before_edits(self):
        with self.workload() as server:
            request, page = prompt(), Studio()
            _, reply = server.exchange(request)
            msg = reply["choices"][0]["message"]
            request["messages"].append(msg)
            request["messages"].extend(page.execute(call) for call in msg["tool_calls"])
            request["messages"][-1]["content"] = "Error: " + PROJECT
            server.exchange(request)
            status = server.snapshot()
            self.assertEqual(
                (status["state"], status["requested"], status["verified"]), ("failed", 27, 26)
            )
            self.assertIsNone(status["pending"])
            self.assertIsNotNone(status["finished_ns"])
            self.assertNotIn(PROJECT, json.dumps(status))

    def test_wrong_workload_or_non_private_output(self):
        for path, count in [(self.model, 72), (studio.RUNS.parent / "other", 11)]:
            with self.assertRaises(ValueError):
                studio.start(path, count)
        self.model.mkdir(parents=True)
        (self.model / "existing").touch()
        with self.assertRaises(ValueError):
            studio.start(self.model)

    def test_legacy_trust_only_in_disposable_studio_profile(self):
        profile = self.root / "Ternlet/Profiles/Default"
        profile.mkdir(parents=True)
        config = profile / "settings.json"
        tabs = profile / "session.json"
        with self.workload() as server:
            settings = dict(
                restoreSession=True,
                selectedAgent="directApi",
                directApi=dict(baseUrl=server.base_url, model="fixture", apiKey=""),
            )
            session = dict(activeIndex=0, tabs=[dict(url=studio.URL)])
            for setup, saved in [
                (dict(settings, selectedAgent="antigravity"), session),
                (dict(settings, directApi=dict(settings["directApi"], apiKey="key")), session),
                (
                    dict(settings, directApi=dict(settings["directApi"], baseUrl="http://localhost")),
                    session,
                ),
                (settings, dict(session, tabs=[dict(url=studio.kinetic.APP)])),
                (settings, dict(session, tabs=session["tabs"] + [dict(url="https://example.org")])),
            ]:
                config.write_text(json.dumps(setup))
                tabs.write_text(json.dumps(saved))
                with self.assertRaises(ValueError):
                    server.enable_legacy_trust()
                self.assertEqual(json.loads(config.read_text()), setup)
            config.write_text(json.dumps(settings))
            tabs.write_text(json.dumps(session))
            server.enable_legacy_trust()
            self.assertEqual(
                json.loads(config.read_text()),
                dict(settings, approvedOrigins=["https://thomasrohde.github.io"]),
            )
            with self.assertRaises(ValueError):
                server.enable_legacy_trust()

    def test_approval_clicks_are_bound_to_operation_and_profile(self):
        ui = Mock(root=self.root, hwnd=42)
        ui.xy.side_effect = lambda x, y: (x, y)
        gui = Mock()
        gui.GetClientRect.return_value = (0, 0, 1360, 848)
        with self.workload() as server, patch.dict(sys.modules, {"win32con": Mock(), "win32gui": gui}):
            request, page = prompt(), Studio()
            review = studio.Approvals(server, legacy=True)
            self.assertFalse(review.poll(ui))
            _, reply = server.exchange(request)
            self.assertFalse(review.poll(ui))
            msg = reply["choices"][0]["message"]
            request["messages"].append(msg)
            request["messages"].extend(page.execute(call) for call in msg["tool_calls"])
            server.exchange(request)
            now = server.snapshot()["exchanges"][-1]["ready_ns"]
            with patch.object(studio.time, "perf_counter_ns", return_value=now):
                self.assertFalse(review.poll(ui))
            with patch.object(studio.time, "perf_counter_ns", return_value=now + 250_000_000):
                with self.assertRaises(ValueError):
                    review.poll(Mock(root=studio.RUNS / "wrong"))
                self.assertTrue(review.poll(ui))
                self.assertFalse(review.poll(ui))
            self.assertEqual([item["index"] for item in review.clicks], [2])
            ui.point.assert_called_once_with(960, 232)
            self.assertEqual(ui.post.call_count, 3)


if __name__ == "__main__":
    unittest.main()
