"""Run with python -B tests/permissions/kinetic_test.py. No browser or provider required."""

from http.client import HTTPConnection
import json
from math import cos, radians, sin
from pathlib import Path
import tempfile
import unittest

import kinetic


PROJECT = "synthetic-project-do-not-log"


def prompt(url=kinetic.APP):
    return {"model": "fixture",
            "messages": [{"role": "system", "content": "synthetic"},
                         {"role": "user", "content": f'[Ternlet active tab 1: "Studio" ({url}) '
                                                     f'| WebMCP tools: ...]\n{kinetic.PROMPT}'}],
            "tools": [{"type": "function", "function": {"name": name}}
                      for name in sorted(kinetic.INVENTORY | {"browser_read_page"})]}


class Studio:
    """Respond with the shape of the page's JSON, without invoking any site code."""

    def __init__(self):
        self.nodes = {}
        self.revision = 0
        self.camera = None

    def execute(self, call):
        tool = call["function"]
        args = json.loads(tool["arguments"])
        name = tool["name"]
        if name in kinetic.EDITS:
            assert (args["projectId"], args["revision"]) == (PROJECT, self.revision)
            self.revision += 1
        data = {"ok": True, "projectId": PROJECT, "revision": self.revision}
        if name == "studio_describe":
            assert args == {"topic": "geometry"}
            data["primitives"] = [{"kind": "torus"}]
        elif name == "scene_inspect":
            nodes = [self.nodes[node] for node in args.get("ids", self.nodes)]
            data.update(nodes=nodes, total=len(nodes), motionCount=0)
        elif name in ("geometry_inspect", "geometry_eval"):
            if name == "geometry_inspect":
                data["id"] = args["id"]
                assert self.nodes[args["id"]]["geometry"] == kinetic.bike.TIRE
            data["diagnostics"] = {"watertight": True}
        elif name == "scene_apply":
            for cmd in args["commands"]:
                if cmd["op"] == "create":
                    node = cmd["node"]
                    assert node["id"] not in self.nodes
                    assert node["geometry"]["kind"] in {"sphere", "cylinder", "pipe", "box", "torus"}
                    assert min(node["scale"]) > 0
                    self.nodes[node["id"]] = node
                elif cmd["op"] == "update":
                    self.nodes[cmd["id"]]["material"].update(cmd["patch"]["material"])
                else:
                    assert cmd["op"] == "lighting"
            data.update(applied=len(args["commands"]), nodes=len(self.nodes))
        elif name == "camera_control":
            assert args["action"] == "set"
            self.camera = data["camera"] = args["patch"]
        elif name == "scene_validate":
            data.update(solids=len(self.nodes), invalid=0, unavailable=0, valid=True)
        elif name == "scene_capture":
            assert args == {"inline": False}
            data.update(objects=len(self.nodes), camera=self.camera)
        else:
            raise AssertionError("Unexpected tool")
        return {"role": "tool", "tool_call_id": call["id"], "content": json.dumps(data)}


class TestBicycle(unittest.TestCase):
    def setUp(self):
        previous = kinetic.RUNS
        self.addCleanup(setattr, kinetic, "RUNS", previous)
        kinetic.RUNS = previous.with_name("perm-kinetic")
        kinetic.RUNS.mkdir(parents=True, exist_ok=True)
        scratch = tempfile.TemporaryDirectory(dir=kinetic.RUNS)
        self.addCleanup(scratch.cleanup)
        self.output = Path(scratch.name)
        self.server = kinetic.start(self.output)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.page = Studio()

    def post(self, request, status=200, **extra):
        client = HTTPConnection(*self.server.server_address, timeout=4)
        try:
            body = json.dumps(request) if request is not None else None
            client.request("POST", "/v1/chat/completions", body,
                           {"Content-Type": "application/json", **extra})
            reply = client.getresponse()
            self.assertEqual(reply.status, status)
            data = json.loads(reply.read())
            if status == 200:
                return data["choices"][0]["message"]
        finally:
            client.close()

    def step(self, request):
        message = self.post(request)
        calls = message["tool_calls"]
        request["messages"].append(message)
        request["messages"].extend(self.page.execute(call) for call in calls)
        return [call["function"]["name"] for call in calls]

    def test_complete_ordered_turn_in_eight_http_requests(self):
        request = prompt()
        names = []
        for _ in range(7):
            names.extend(self.step(request))
        self.assertEqual(self.post(request)["content"], kinetic.DONE)
        self.assertEqual(names, ["studio_describe", "scene_inspect", "geometry_eval", "scene_apply",
                                 "scene_apply", "geometry_inspect", "scene_inspect", "scene_apply",
                                 "camera_control", "scene_validate", "scene_capture"])
        self.assertEqual(sum(name in kinetic.READS for name in names), 7)
        self.assertEqual(len(self.page.nodes), 97)
        self.assertEqual(self.page.nodes["down-tube"]["material"]["color"], kinetic.bike.SIGNAL)
        self.assertEqual(self.page.camera, kinetic.bike.CAMERA)
        self.assertEqual(len(list(self.output.glob("request-*.json"))), 8)
        record = json.loads((self.output / "summary.json").read_text())
        self.assertEqual((record["state"], record["requested"], record["verified"], record["revision"]),
                         ("complete", 11, 11, 4))
        for path in self.output.glob("*.json"):
            text = path.read_text()
            self.assertNotIn(PROJECT, text)
            self.assertNotIn(kinetic.PROMPT, text)
        self.post(request, 400)  # No replay into another turn.

    def test_existing_scene_never_receives_an_edit(self):
        request = prompt(kinetic.URL)
        self.page.nodes["existing"] = {"id": "existing"}
        self.step(request)
        self.assertIn("empty project", self.post(request)["content"])
        self.assertEqual(self.server.run.calls, 3)

    def test_stop_on_stale_project_or_revision(self):
        request = prompt()
        self.step(request)
        self.step(request)
        data = json.loads(request["messages"][-1]["content"])
        data["revision"] += 1
        request["messages"][-1]["content"] = json.dumps(data)
        self.assertIn("revision changed", self.post(request)["content"])
        self.assertEqual(self.server.run.verified, 3)

    def test_stop_if_reply_refers_to_another_project(self):
        request = prompt()
        self.step(request)
        msg = request["messages"][-1]
        msg["content"] = json.dumps(dict(json.loads(msg["content"]), projectId="other"))
        self.assertIn("Project or revision changed", self.post(request)["content"])
        self.assertEqual(self.server.run.calls, 3)

    def test_stop_before_mutation_if_replies_arrive_out_of_order(self):
        request = prompt()
        self.step(request)
        request["messages"][-2:] = reversed(request["messages"][-2:])
        self.assertIn("result ID", self.post(request)["content"])
        self.assertEqual(self.server.run.calls, 3)

    def test_invalid_solid_never_reported_as_success(self):
        request = prompt()
        for _ in range(7):
            self.step(request)
        msg = request["messages"][-2]
        msg["content"] = json.dumps(dict(json.loads(msg["content"]), valid=False, invalid=1))
        self.assertIn("Scene validation failed", self.post(request)["content"])
        self.assertEqual(self.server.run.verified, 9)
        self.assertEqual(self.server.run.state, "failed")

    def test_denial_never_invents_a_completed_operation(self):
        request = prompt()
        self.step(request)
        request["messages"][-1]["content"] = f"Error: denied {PROJECT}"
        self.assertIn("denied", self.post(request)["content"])
        self.assertEqual(self.server.run.state, "failed")
        self.assertNotIn(PROJECT, (self.output / "summary.json").read_text())

    def test_reject_sibling_application_and_missing_schema(self):
        for req in [prompt(kinetic.APP.rstrip("/") + "-copy/"), prompt()]:
            if kinetic.APP in req["messages"][1]["content"]:
                req["tools"] = [t for t in req["tools"] if t["function"]["name"] != "scene_apply"]
            record, response = kinetic.Bicycle().respond(req)
            self.assertEqual(record["state"], "failed")
            self.assertNotIn("tool_calls", response["choices"][0]["message"])

    def test_wrong_model_or_reused_conversation(self):
        reused = prompt()
        reused["messages"].append({"role": "user", "content": "second prompt"})
        for req in [dict(prompt(), model="other"), reused]:
            record, response = kinetic.Bicycle().respond(req)
            self.assertEqual(record["state"], "failed")
            self.assertNotIn("tool_calls", response["choices"][0]["message"])

    def test_loopback_only_and_no_credentials(self):
        self.assertEqual(self.server.server_address[0], "127.0.0.1")
        for key in ["Host", "Origin", "Authorization", "Referer", "Cookie", "Sec-Fetch-Site"]:
            # Invalid headers must fail before reading any body. Sending a body
            # to an already closed socket can reset the connection on Windows.
            self.post(None, 403, **{key: "synthetic-test"})
        self.assertEqual(self.server.run.index, 0)
        with self.assertRaises(ValueError):
            kinetic.start(self.output)
        with self.assertRaises(ValueError):
            kinetic.start(kinetic.RUNS.parent / "other")

    def test_rod_ends_are_connected_in_studio_xyz_coordinates(self):
        start, end = [-50, 4.5, 34], [-10, 2.6, 27]
        node = kinetic.bike.rod("test", start, end, .97, "#555555")["node"]
        a, b, _ = map(radians, node["rotation"])
        axis = [sin(b), -sin(a) * cos(b), cos(a) * cos(b)]
        for sign, target in [(-1, start), (1, end)]:
            for mid, direction, expected in zip(node["position"], axis, target):
                got = mid + sign * direction * node["scale"][2] / 2
                self.assertAlmostEqual(got, expected, places=4)


if __name__ == "__main__":
    unittest.main()
