"""Scripted Direct API responder for one fresh, synthetic Kinetic Studio tab.

Use start(empty_run_directory), point Ternlet's keyless Direct API to
server.base_url, open URL, wait for the required tools, then send PROMPT.
Use a new disposable profile and server for each mode. Close the server with
shutdown() and server_close(). This module never starts or drives a browser.
See kinetic.md for the expected sequence and a separate live-provider prompt.
"""

from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import re
import sys
import threading

import kinetic_bike as bike

HERE = Path(__file__).resolve().parent
RUNS = HERE.parents[1] / "target" / "permission-runs"
sys.path.insert(0, str(HERE.parent / "agent-files"))
from model import Handler, write_json  # noqa: E402

APP = "https://thomasrohde.github.io/kinetic-studio/"
URL = APP + "?new=1"
PROMPT = "Build a road racing bicycle in this blank Kinetic Studio project. Inspect, refine and validate it."
DONE = "Bicycle verified. All 97 solids passed scene validation. The orange finish and camera are set."
READS = {"studio_describe", "scene_inspect", "geometry_eval", "geometry_inspect",
         "scene_validate", "scene_capture"}
EDITS = {"scene_apply", "camera_control"}
INVENTORY = READS | EDITS | {"scene_history", "project_export", "timeline_control", "motion_define"}
CHASSIS, EQUIPMENT, FINISH = list(bike.chassis()), list(bike.components()), list(bike.refinement())
SOLIDS = len(CHASSIS) + len(EQUIPMENT)
SAMPLE = ["down-tube", "saddle", "chainring"]


class Stop(Exception):
    """Only raise with fixed public text. No raw arguments or replies in evidence."""


def check(condition, reason):
    if not condition:
        raise Stop(reason)


def plan():
    # The direct host permits eight HTTP exchanges. Read calls share batches.
    # Never queue an edit behind an unchecked change or a project discovery.
    yield [("studio_describe", {"topic": "geometry"}),
           ("scene_inspect", {"detail": "summary"}),
           ("geometry_eval", {"geometry": bike.TIRE})]
    yield [("scene_apply", {"label": "Build the frame and spoked wheels", "commands": CHASSIS})]
    yield [("scene_apply", {"label": "Fit the drivetrain, saddle and drop bars", "commands": EQUIPMENT})]
    yield [("geometry_inspect", {"id": "front-tire"}),
           ("scene_inspect", {"detail": "nodes", "ids": SAMPLE})]
    yield [("scene_apply", {"label": "Refine the orange finish and studio lighting", "commands": FINISH})]
    yield [("camera_control", {"action": "set", "patch": bike.CAMERA})]
    yield [("scene_validate", {}), ("scene_capture", {"inline": False})]


class Bicycle:
    prompt = PROMPT
    done = DONE

    def __init__(self):
        self.steps = plan()
        self.pending = []
        self.index = self.calls = self.verified = self.revision = 0
        self.project = None
        self.state = "running"
        self.reason = None

    def verify(self, name, args, data):
        check(isinstance(data, dict) and data.get("ok") is True, "Studio operation failed")
        if self.project is None:
            self.project = data.get("projectId")
            check(isinstance(self.project, str) and
                  re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._:-]{0,95}", self.project),
                  "Missing or invalid project ID")
        revision = self.revision + (name in EDITS)
        check(data.get("projectId") == self.project and type(data.get("revision")) is int
              and data["revision"] == revision, "Project or revision changed")
        if name == "studio_describe":
            check(any(p.get("kind") == "torus" for p in data["primitives"]), "Unexpected geometry guide")
        elif name == "scene_inspect" and args["detail"] == "summary":
            check(data["total"] == 0 and data["nodes"] == [] and data["motionCount"] == 0,
                  "Only a new, empty project may be edited")
        elif name == "scene_inspect":
            check({node["id"] for node in data["nodes"]} == set(SAMPLE), "Expected parts are missing")
        elif name in ("geometry_eval", "geometry_inspect"):
            check(data["diagnostics"]["watertight"] is True, "Tire geometry failed inspection")
            if name == "geometry_inspect":
                check(data["id"] == args["id"], "Wrong part inspected")
        elif name == "scene_apply":
            count = len(CHASSIS) if revision == 1 else SOLIDS
            check(data["applied"] == len(args["commands"]) and data["nodes"] == count,
                  "Incomplete edit")
        elif name == "scene_validate":
            check(data.get("valid") is True and data.get("solids") == SOLIDS
                  and data["invalid"] == 0 and data["unavailable"] == 0, "Scene validation failed")
        elif name in ("camera_control", "scene_capture"):
            check(all(data["camera"][key] == value for key, value in bike.CAMERA.items()),
                  "Unexpected camera")
            if name == "scene_capture":
                check(data["objects"] == SOLIDS, "Incomplete final scene")
        self.revision = revision

    def advance(self, request):
        messages = request["messages"]
        # The studio consumes ?new=1 via history.replaceState once it starts.
        users = [msg["content"] for msg in messages if msg["role"] == "user"]
        check(request.get("model") == "fixture" and len(users) == 1 and isinstance(users[0], str),
              "Use a fresh chat with the fixture model")
        context = re.findall(r'^\[Ternlet active tab \d+: "[^"\r\n]*" \(([^)\r\n]+)\) \| WebMCP tools:',
                             users[0], flags=re.MULTILINE)
        check(context in ([APP], [URL]) and users[0].rstrip().endswith("\n" + self.prompt),
              "Use the fixture prompt on the studio tab")
        names = [tool["function"]["name"] for tool in request.get("tools", [])]
        check(all(names.count(name) == 1 for name in INVENTORY), "Wait for the required studio tools")
        if self.pending:
            results = messages[-len(self.pending):]
            check(len(results) == len(self.pending), "Missing operation results")
            for msg, (call_id, name, args) in zip(results, self.pending):
                check(msg.get("role") == "tool" and msg.get("tool_call_id") == call_id,
                      "Unexpected operation result ID")
                raw = msg["content"]
                check(isinstance(raw, str) and not raw.startswith("Error:"), "Tool was denied or failed")
                self.verify(name, args, json.loads(raw))
                self.verified += 1
        self.pending = []
        for name, args in next(self.steps, []):
            if name in EDITS:
                args = dict(args, projectId=self.project, revision=self.revision)
            self.calls += 1
            self.pending.append((f"call_{self.calls:04d}", name, args))
        if not self.pending:
            self.state = "complete"
            return {"role": "assistant", "content": self.done}
        return {"role": "assistant", "content": None, "tool_calls": [
            {"id": call_id, "type": "function",
             "function": {"name": name, "arguments": json.dumps(args, separators=(",", ":"))}}
            for call_id, name, args in self.pending]}

    def respond(self, request):
        if self.state != "running":
            raise ValueError("This single-use fixture has finished")
        self.index += 1
        try:
            message = self.advance(request)
        except (Stop, ValueError, TypeError, KeyError, AttributeError, StopIteration, RecursionError) as error:
            self.state = "failed"
            self.reason = str(error) if isinstance(error, Stop) else "Unexpected tool result format"
            message = {"role": "assistant", "content": f"Bicycle fixture stopped. {self.reason}."}
        calls = message.get("tool_calls", [])
        record = {"index": self.index, "status": 200, "state": self.state, "reason": self.reason,
                  "tools": [call["function"]["name"] for call in calls],
                  "requested": self.calls, "verified": self.verified, "revision": self.revision}
        response = {"id": f"kinetic_{self.index}", "object": "chat.completion", "created": 0,
                    "model": "kinetic-fixture", "choices": [{"index": 0, "message": message,
                    "finish_reason": "tool_calls" if calls else "stop"}]}
        return record, response


class NativeHandler(Handler):
    def do_POST(self):
        # The shared handler also checks Host, Origin and the exact API route.
        blocked = ("Authorization", "Proxy-Authorization", "Cookie", "Referer", "Sec-Fetch-Site")
        if (self.client_address[0] != "127.0.0.1" or any(h in self.headers for h in blocked)
                or self.headers.get_content_type() != "application/json"):
            return self.send_json(403, {"error": {"message": "Native loopback requests only"}})
        super().do_POST()


class StudioServer(ThreadingHTTPServer):
    def __init__(self, output):
        self.output = output
        self.lock = threading.Lock()
        self.run = Bicycle()
        super().__init__(("127.0.0.1", 0), NativeHandler)
        self.authority = f"127.0.0.1:{self.server_port}"
        self.base_url = f"http://{self.authority}/v1"

    def exchange(self, request):
        with self.lock:
            record, response = self.run.respond(request)
            write_json(self.output / f"request-{self.run.index:04d}.json", record)
            write_json(self.output / "summary.json", record)
            return 200, response


def start(output):
    """Serve one journey, writing only synthetic counts, statuses and tool names."""
    output = Path(output).resolve()
    if RUNS not in output.parents:
        raise ValueError("Use a fresh directory inside target/permission-runs")
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        raise ValueError("Use an empty run directory")
    server = StudioServer(output)
    try:
        write_json(output / "ready.json", {"baseUrl": server.base_url})
        threading.Thread(target=server.serve_forever, kwargs={"poll_interval": .1}, daemon=True).start()
    except Exception:
        server.server_close()
        raise
    return server
