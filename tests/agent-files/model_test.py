"""Run with python -B tests/agent-files/model_test.py using only the standard library."""

import base64
import hashlib
from http.client import HTTPConnection
import json
from pathlib import Path
import tempfile
import unittest

import model


class ModelTest(unittest.TestCase):
    def setUp(self):
        model.RUNS.mkdir(parents=True, exist_ok=True)
        folder = tempfile.TemporaryDirectory(dir=model.RUNS)
        self.addCleanup(folder.cleanup)
        self.output = Path(folder.name)
        self.server = model.start(self.output)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def read(self, file):
        return json.loads((self.output / file).read_text(encoding="utf-8"))

    def post(self, messages, origin=False):
        request = {"model": "probe", "messages": messages, "tools": [{
            "type": "function", "function": {"name": "sample_tool", "description": "test-schema"},
        }]}
        headers = {"Content-Type": "application/json", "Authorization": "Bearer synthetic-key"}
        if origin:
            headers["Origin"] = "https://example.invalid"
        conn = HTTPConnection(*self.server.server_address, timeout=3)
        try:
            conn.request("POST", "/v1/chat/completions", json.dumps(request), headers)
            response = conn.getresponse()
            return response.status, json.loads(response.read())
        finally:
            conn.close()

    def test_queue_and_ordered_redacted_evidence(self):
        self.assertEqual(self.read("ready.json"), {"baseUrl": self.server.base_url})
        self.assertTrue(self.server.base_url.startswith("http://127.0.0.1:"))
        queue = [
            {"tool": "sample_tool", "args": {"value": "test-argument"},
             "contains": ["test-document", "test-schema", "synthetic-key"]},
            {"text": "Done", "contains": ["test-result", "not present"]},
            {"error": 429},
        ]
        model.write_json(self.output / "queue.json", queue)
        image = b"\x89PNG\r\n\x1a\nsynthetic-only"
        encoded = base64.b64encode(image).decode()
        text = (model.DATA_BLOCK + '{"attachment":"a.pdf","id":"test-id"}\n\n' +
                model.DATA_BLOCK + '{"attachment":"a.pdf","text":"test-document"}\n')
        messages = [{"role": "user", "content": [
            {"type": "text", "text": text},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64," + encoded}},
        ]}]
        status, response = self.post(messages)
        self.assertEqual(status, 200)
        first = response["choices"][0]
        self.assertEqual(first["finish_reason"], "tool_calls")
        call = first["message"]["tool_calls"][0]
        self.assertEqual(call["function"]["name"], "sample_tool")
        self.assertEqual(json.loads(call["function"]["arguments"]), queue[0]["args"])
        self.assertEqual(self.read("queue.json"), queue[1:])
        log = self.read("request-0001.json")
        self.assertEqual(log["tools"], ["sample_tool"])
        self.assertEqual(log["matches"], [True, False, False])
        self.assertEqual((log["images"], log["files"]), (1, 1))
        self.assertEqual(log["messages"][0]["content"][1]["sha256"], hashlib.sha256(image).hexdigest())
        messages.extend([first["message"], {"role": "tool", "content": "test-result", "tool_call_id": call["id"]}])
        status, response = self.post(messages)
        self.assertEqual(status, 200)
        self.assertEqual(response["choices"][0]["message"], {"role": "assistant", "content": "Done"})
        second = self.read("request-0002.json")
        self.assertEqual(second["matches"], [True, False])
        self.assertEqual([m["role"] for m in second["messages"]], ["user", "assistant", "tool"])
        self.assertEqual(self.post(messages)[0], 429)
        self.assertEqual(self.read("request-0003.json")["status"], 429)
        self.assertEqual(self.read("queue.json"), [])
        status, response = self.post(messages)
        self.assertEqual(status, 200)
        self.assertIn("1 image(s) and 1 file(s)", response["choices"][0]["message"]["content"])
        for path in self.output.glob("request-*.json"):
            log = path.read_text()
            for data in [encoded, "test-argument", "test-document", "test-id", "test-result",
                         "test-schema", "synthetic-key", "a.pdf"]:
                self.assertNotIn(data, log)

    def test_invalid_requests_preserve_the_queue(self):
        queue = [{"text": "Pending"}]
        model.write_json(self.output / "queue.json", queue)
        self.assertEqual(self.post([], origin=True)[0], 403)
        self.assertEqual(self.post([])[0], 400)
        message = {"role": "user", "content": [{"type": "image_url", "image_url": {
            "url": "https://example.invalid/image.png",
        }}]}
        self.assertEqual(self.post([message])[0], 400)
        self.assertEqual(self.read("queue.json"), queue)
        self.assertFalse(list(self.output.glob("request-*.json")))
        model.write_json(self.output / "queue.json", [{"error": 200}])
        self.assertEqual(self.post([{"role": "user", "content": "ok"}])[0], 400)
        self.assertEqual(self.read("queue.json"), [{"error": 200}])

    def test_rejects_reuse_or_output_outside_test_runs(self):
        for path in [self.output, model.RUNS, model.RUNS.parent / "not-a-run"]:
            with self.assertRaises(ValueError):
                model.start(path)


if __name__ == "__main__":
    unittest.main()
