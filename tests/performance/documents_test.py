"""Offline checks for the Windows benchmark. Never launches Ternlet."""

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

if sys.platform == "win32":
    import documents


@unittest.skipUnless(sys.platform == "win32", "Windows native harness")
class TestDocuments(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def test_synthetic_files(self):
        import pymupdf

        documents.large_documents(self.root)
        log = self.root / "log.txt"
        self.assertEqual(log.stat().st_size, 12 * 1024 * 1024)
        with log.open("rb") as stream:
            self.assertTrue(stream.read(64).startswith(b"HARBOUR-LOG"))
        with pymupdf.open(self.root / "manifest.pdf") as pdf:
            self.assertEqual(len(pdf), 256)
            self.assertIn("MANIFEST-0001", pdf[0].get_text())
            self.assertIn("MANIFEST-0256", pdf[255].get_text())
        with self.assertRaises(FileExistsError):
            documents.large_documents(self.root)

    def test_markers_exclude_typed_data(self):
        # Substitute a synthetic window, clock and durable transcript. The
        # driver still has to observe every input in the saved draft.
        run = object.__new__(documents.Documents)
        run.ui = Mock()
        run.markers = {}
        run.keys = {}
        posted = []
        ticks = 0

        def step(seconds):
            nonlocal ticks
            ticks += round(seconds * 1e9)

        def post(hwnd, message, character, repeat):
            self.assertIs(hwnd, run.ui.hwnd)
            self.assertEqual((message, repeat), (documents.wc.WM_CHAR, 1))
            self.assertEqual(run.ui.verify.call_count, len(posted) + 1)
            run.ui.verify.assert_called_with(hwnd)
            self.assertEqual(run.keys["observed"][-1], ticks)
            posted.append(chr(character))

        def chats():
            return [{"draft": "".join(posted)}]

        run.chats = chats
        with (
            patch.object(documents.gui, "PostMessage", post),
            patch.object(documents.time, "sleep", step),
            patch.object(documents.time, "perf_counter", lambda: ticks / 1e9),
            patch.object(documents.time, "perf_counter_ns", lambda: ticks),
        ):
            state = run.draft_during("observed", "synthetic input", lambda: ticks >= 90_000_000)
        self.assertEqual(state["draft"], "synthetic input")
        self.assertEqual(len(run.keys["observed"]), len(state["draft"]))
        self.assertEqual(run.markers["observed"], 90_000_000)
        self.assertNotIn(state["draft"], json.dumps([run.markers, run.keys]))


if __name__ == "__main__":
    unittest.main()
