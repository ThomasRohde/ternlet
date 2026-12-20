"""Standard library checks for the native benchmark sources, no browser required."""

from http.client import HTTPConnection
import json
from pathlib import Path
import subprocess
import sys
import threading
import time
import unittest

import workloads

ROOT = Path(__file__).resolve().parents[2] / "target/permission-runs/offline"


def post(w, body, **headers):
    url = w.settings["directApi"]["baseUrl"]
    http = HTTPConnection(url.removeprefix("http://").removesuffix("/v1"), timeout=3)
    try:
        http.request(
            "POST",
            "/v1/chat/completions",
            json.dumps(body),
            {"Content-Type": "application/json", **headers},
        )
        response = http.getresponse()
        return response.status, json.loads(response.read())
    finally:
        http.close()


def query(w, i):
    url = w.tabs[i]["url"]
    text = f'[Ternlet active tab {i}: "Frame shop" ({url}) | WebMCP tools: frame_inspect, frame_apply]\n'
    return dict(
        model="fixture",
        messages=[dict(role="user", content=text + w.prompts[i])],
        tools=[dict(function=dict(name=tool)) for tool in ("frame_inspect", "frame_apply")],
    )


def simulate_site(w, i, body):
    """Provide an independent reply for each issued operation, preserving IDs."""
    status, data = post(w, body)
    if status != 200:
        raise AssertionError(f"Unexpected provider status {status}")
    answer = data["choices"][0]["message"]
    body["messages"].append(answer)
    for call in answer.get("tool_calls", []):
        tool = call["function"]
        args = json.loads(tool["arguments"])
        if args["station"] != i or tool["name"] not in ("frame_inspect", "frame_apply"):
            raise AssertionError("Wrong tool or site")
        result = dict(
            args,
            revision=args["serial"] if tool["name"] == "frame_apply" else 0,
            triangles=sum(row["quality"]["triangles"] for row in args["parts"]),
        )
        body["messages"].append(dict(role="tool", content=json.dumps(result), tool_call_id=call["id"]))
    return answer["content"]


class WorkloadTest(unittest.TestCase):
    def test_interleaved_sites_and_repeated_edits(self):
        with workloads.start(ROOT, ["read", "edit", "review"], count=9, parts=4) as w:
            self.assertEqual(len({t["url"] for t in w.tabs}), 3)
            self.assertEqual(len(w.sessions), 3)
            inputs = [query(w, i) for i in range(3)]
            for cycle in (1, 2):
                if cycle == 2:
                    for body in inputs:
                        body["messages"].append(body["messages"][0])
                for _ in range(5):
                    for i in [2, 0, 1]:
                        self.assertIsNone(simulate_site(w, i, inputs[i]))
                for i in range(3):
                    self.assertEqual(simulate_site(w, i, inputs[i]), w.expected(i))
                    state = w.state(i)
                    self.assertEqual(state["turns"], cycle)
                    self.assertEqual(state["requested"], 9)
                    self.assertEqual(state["verified"], 9)
                    self.assertEqual(state["phase"], "complete")
                    self.assertEqual(state["revision"], 9 * cycle if i else 0)
                    self.assertGreater(state["result_bytes"], 7000)
                    self.assertLessEqual(state["started_ns"], state["finished_ns"])

    def test_site_restore_and_events(self):
        with workloads.start(ROOT, ["idle"]) as w:
            url = w.tabs[0]["url"]
            http = HTTPConnection(url.removeprefix("http://").rstrip("/"), timeout=3)
            try:
                for route, expected in [
                    ("/", 200),
                    ("/parts.js", 200),
                    ("/ready", 200),
                    ("/clicked", 200),
                    ("/scrolled", 200),
                    ("/settings.json", 404),
                ]:
                    http.request("GET", route, headers={"Referer": url})
                    response = http.getresponse()
                    response.read()
                    self.assertEqual(response.status, expected)
                self.assertTrue(w.state(0)["ready"])
                self.assertEqual(w.state(0)["scrolled"], 1)
                self.assertEqual(w.state(0)["clicks"], 1)
            finally:
                http.close()

    def test_bad_reply_wrong_origin_and_browser_requests(self):
        with workloads.start(ROOT, ["read", "edit"], count=1) as w:
            body = query(w, 0)
            for headers in ({"Origin": w.tabs[0]["url"]}, {"Authorization": "synthetic"}):
                self.assertEqual(post(w, body, **headers)[0], 403)
            self.assertEqual(w.state(0)["phase"], "idle")
            simulate_site(w, 0, body)
            body["messages"][-1]["content"] = "unrelated text"
            self.assertEqual(post(w, body)[0], 400)
            self.assertEqual(w.state(0)["phase"], "failed")
            self.assertNotIn("unrelated text", json.dumps(w.state(0)))
            body = query(w, 1)
            body["messages"][0]["content"] = body["messages"][0]["content"].replace(
                w.tabs[1]["url"], w.tabs[0]["url"]
            )
            self.assertEqual(post(w, body)[0], 400)
            self.assertEqual(w.state(1)["phase"], "failed")

    def test_acp_wire_stream_and_cancel_resume(self):
        with workloads.start(ROOT, ["stream", "hold"], seconds=0.2) as w:
            args = w.settings["customAgent"]["args"].split("--acp ")[1].split()
            command = [sys.executable, "-I", "-B", "-u", workloads.__file__, "--acp", *args]
            with subprocess.Popen(
                command,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            ) as proc:
                # Bound stdout.readline even if a future adapter stops replying.
                deadline = threading.Timer(15, proc.kill)
                deadline.start()

                def send(method, request_id, **params):
                    frame = dict(jsonrpc="2.0", method=method, params=params)
                    if request_id:
                        frame["id"] = request_id
                    proc.stdin.write((json.dumps(frame) + "\n").encode())
                    proc.stdin.flush()

                def receive():
                    return json.loads(proc.stdout.readline())

                def prompt(text):
                    send(
                        "session/prompt",
                        3,
                        sessionId="frame-shop",
                        prompt=[dict(type="text", text=text)],
                    )

                def wait_phase(i, phase):
                    deadline = time.monotonic() + 3
                    while w.state(i)["phase"] != phase and time.monotonic() < deadline:
                        time.sleep(0.01)
                    self.assertEqual(w.state(i)["phase"], phase)

                try:
                    send("initialize", 1)
                    self.assertEqual(receive()["result"]["protocolVersion"], 1)
                    send("session/new", 2)
                    self.assertEqual(receive()["result"]["sessionId"], "frame-shop")
                    prompt(w.prompts[0])
                    text = [receive()["params"]["update"]["content"]["text"] for _ in range(20)]
                    self.assertEqual("".join(text), w.expected(0))
                    self.assertEqual(receive()["result"]["stopReason"], "end_turn")
                    wait_phase(0, "complete")
                    self.assertEqual(w.state(0)["verified"], 20)
                    prompt(w.prompts[1])
                    self.assertEqual(receive()["method"], "session/update")
                    wait_phase(1, "running")
                    send("session/cancel", None, sessionId="frame-shop")
                    self.assertEqual(receive()["result"]["stopReason"], "cancelled")
                    wait_phase(1, "cancelled")
                    prompt(w.resume(1))
                    self.assertEqual(receive()["params"]["update"]["content"]["text"], w.expected(1))
                    self.assertEqual(receive()["result"]["stopReason"], "end_turn")
                    wait_phase(1, "complete")
                    self.assertEqual(w.state(1)["turns"], 2)
                finally:
                    deadline.cancel()
                    proc.stdin.close()
                    try:
                        proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        proc.terminate()


if __name__ == "__main__":
    unittest.main()
