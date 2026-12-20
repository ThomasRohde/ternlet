"""Offline checks for scene.py. Run with python -B tests/performance/scene_test.py."""

import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import scene
from kinetic_test import PROJECT, Studio, prompt


class Page(Studio):
    """Reuse the original static-bike stand-in. Add the rig and sampling replies."""

    def __init__(self):
        super().__init__()
        self.calls = []
        self.motions = []
        self.enabled = False
        self.playing = False

    def evaluate(self, script):
        if script == scene.READY:
            return True
        if script == "window.__bikeFixture.transport":
            return "test"
        assert script.startswith("window.__bikeFixture.run(") and script.endswith(")")
        pairs = json.loads(script.partition("(")[2][:-1])
        self.calls.extend(pairs)
        return [self.invoke(name, args) for name, args in pairs]

    def invoke(self, name, args):
        result = dict(ok=True, projectId=PROJECT, revision=self.revision)
        if name in scene.EDITS or name in ("motion_define", "timeline_control"):
            assert (args["projectId"], args["revision"]) == (PROJECT, self.revision)
        if name == "scene_apply" and self.revision == 4:
            for cmd in args["commands"]:
                if cmd["op"] == "create":
                    self.nodes[cmd["node"]["id"]] = cmd["node"]
                elif cmd["op"] == "update":
                    self.nodes[cmd["id"]].update(cmd["patch"])
            self.revision += 1
            return dict(
                result, revision=self.revision, applied=len(args["commands"]), nodes=len(self.nodes)
            )
        if name == "motion_define":
            self.motions = [dict(m, enabled=True) for m in args["motions"]]
            self.revision += 1
            return dict(result, revision=self.revision, applied=len(self.motions))
        if name == "scene_inspect" and args["detail"] == "motion":
            return dict(result, motions=dict(items=self.motions))
        if name == "scene_inspect" and args["detail"] == "world":
            nodes = [
                dict(id=n, worldOrigin=[args["time"] * (-1 if n == "lower-chain" else 1), 0, 0])
                for n in args["ids"]
            ]
            return dict(result, nodes=nodes)
        if name == "sound_inspect":
            return dict(
                result,
                mix=dict(mute=True),
                sources=2,
                events=239,
                streams=1,
                playback=dict(enabled=self.enabled, audible=False),
            )
        if name == "timeline_control":
            self.playing = args["playing"]
            return dict(result, timeline=dict(time=args["time"], playing=self.playing))
        if name == "scene_validate":
            solids = sum("geometry" in n for n in self.nodes.values())
            return dict(result, valid=True, invalid=0, unavailable=0, triangles=12345, solids=solids)
        call = dict(id="synthetic", function=dict(name=name, arguments=json.dumps(args)))
        return json.loads(self.execute(call)["content"])


class TestScene(unittest.TestCase):
    def test_setup_preserves_solid_count_and_camera(self):
        page = Page()
        evidence = scene.prepare(page.evaluate)
        self.assertEqual((evidence["solids"], evidence["motions"], evidence["revision"]), (97, 9, 6))
        self.assertTrue(evidence["muted"])
        self.assertGreater(evidence["sound_events"], 0)
        self.assertEqual(evidence["sound_streams"], 1)
        self.assertFalse(page.playing)
        self.assertNotIn(PROJECT, json.dumps(evidence))
        self.assertEqual(scene.camera(page.evaluate), scene.bike.CAMERA)
        page.camera = dict(page.camera, position=[75, 120, 52])
        self.assertEqual(scene.reset(page.evaluate), scene.bike.CAMERA)
        self.assertTrue(scene.play(page.evaluate, True)["playing"])
        self.assertFalse(scene.play(page.evaluate, False)["playing"])
        page.enabled = True
        with self.assertRaises(scene.studio.kinetic.Stop):
            scene.play(page.evaluate, True)
        self.assertFalse(page.playing)
        self.assertNotIn("sound_render", [name for name, _ in page.calls])

    def test_nonempty_scene_never_edited(self):
        page = Page()
        page.nodes["existing"] = dict(id="existing")
        with self.assertRaises(scene.studio.kinetic.Stop):
            scene.prepare(page.evaluate)
        self.assertTrue(all(name in scene.READS for name, _ in page.calls))

    def test_assembly_and_motion(self):
        page = Page()
        scene.prepare(page.evaluate)
        parts = page.nodes
        self.assertEqual(
            set(parts) - {n for n, p in parts.items() if not p.get("geometry")},
            {c["node"]["id"] for c in scene.CHASSIS + scene.EQUIPMENT},
        )
        for name in parts:
            seen = set()
            while name:
                self.assertNotIn(name, seen)
                seen.add(name)
                name = parts[name].get("parentId")
        self.assertEqual(parts["front-wheel"]["parentId"], "fork-set")
        self.assertEqual(parts["bars"]["parentId"], "fork-set")
        self.assertEqual(parts["rear-spoke-0"]["parentId"], "rear-wheel")
        self.assertEqual(parts["cassette"]["parentId"], "rear-wheel")
        self.assertEqual(parts["near-crank"]["parentId"], "crank-set")
        tracks = {m["targetId"]: m for m in page.motions}
        for target in tracks:
            self.assertIn(target, parts)
        for name, sign in [("upper-chain", 1), ("lower-chain", -1)]:
            keys = tracks[name]["keys"]
            self.assertEqual((keys[0]["time"], keys[-1]["time"]), (0, scene.DURATION))
            self.assertEqual(keys[0]["value"], keys[-1]["value"])
            self.assertTrue(all(a["time"] < b["time"] for a, b in zip(keys, keys[1:])))
            self.assertAlmostEqual(keys[1]["value"] - keys[2]["value"], sign * scene.PITCH)
            self.assertLessEqual(len(keys), 4096)

    def test_control_and_native_read_batches_match(self):
        for count in (11, 71):
            with self.subTest(count=count), tempfile.TemporaryDirectory() as root:
                page = Page()
                scene.prepare(page.evaluate, animate=False)
                page.calls.clear()
                control = scene.reads(page.evaluate, count)
                self.assertEqual(control["verified"], count)
                self.assertTrue(all(name in scene.READS for name, _ in page.calls))
                with patch.object(scene.studio, "RUNS", Path(root).resolve()):
                    server = scene.start(Path(root) / "run" / "model", count)
                    request = prompt()
                    user = request["messages"][-1]
                    user["content"] = user["content"].replace(scene.studio.PROMPT, scene.PROMPT)
                    agent_calls = []
                    try:
                        for _ in range(8):
                            _, response = server.exchange(request)
                            msg = response["choices"][0]["message"]
                            request["messages"].append(msg)
                            for call in msg.get("tool_calls", []):
                                tool = call["function"]
                                agent_calls.append([tool["name"], json.loads(tool["arguments"])])
                                request["messages"].append(page.execute(call))
                        self.assertEqual(server.snapshot()["state"], "complete")
                        self.assertEqual(server.snapshot()["verified"], count)
                        self.assertEqual(page.calls, agent_calls)
                    finally:
                        server.shutdown()
                        server.server_close()

    def test_reads_require_correct_bike_and_project(self):
        page = Page()
        scene.prepare(page.evaluate)
        data = page.evaluate(scene.read_script())
        self.assertEqual(scene.verify_reads(data)["verified"], 71)
        for key, value in [("revision", 14), ("projectId", "other"), ("solids", 96)]:
            bad = [*data[:-1], dict(data[-1], **{key: value})]
            with self.assertRaises(scene.studio.kinetic.Stop):
                scene.verify_reads(bad)
        data[0]["nodes"][0]["material"]["color"] = "#141414"
        with self.assertRaises(scene.studio.kinetic.Stop):
            scene.verify_reads(data)

    def test_registration_with_real_bridge(self):
        # Same injected source as Ternlet. No desktop, network or browser.
        code = r"""
const assert = require("node:assert/strict");
const { webcrypto: crypto } = require("node:crypto");
const fs = require("node:fs");
const vm = require("node:vm");
const input = JSON.parse(fs.readFileSync(0, "utf8"));
const bridge = fs.readFileSync(process.argv[1], "utf8");
async function run(host, href) {
  const events = [];
  const location = new URL(href);
  const win = { location, isSecureContext: true };
  win.top = win;
  const listeners = new Map();
  const doc = {
    readyState:"loading", addEventListener(name, handler) { listeners.set(name, handler); },
    querySelector: name => name.startsWith("canvas") ? {} : null, querySelectorAll: () => []
  };
  let send;
  if (host) win.chrome = { webview: {
    addEventListener(type, cb) { send = data => cb({ data }); },
    postMessage(data) { events.push(data); }
  }};
  const scope = vm.createContext({ window:win, document:doc, location, navigator:{},
    performance, queueMicrotask, crypto, AbortController, DOMException });
  const js = code => vm.runInContext(code, scope);
  js(input.init);
  if (host === true) js(bridge);
  const original = doc.modelContext?.registerTool;
  doc.readyState = "interactive";
  listeners.get("readystatechange")?.();
  if (host === "unavailable") {
    assert.equal(doc.modelContext, undefined);
    assert.equal(win.__bikeFixture, undefined);
    return;
  }
  if (href !== input.url) {
    assert.equal(doc.modelContext?.registerTool, original);
    assert.equal(win.__bikeFixture, undefined);
    return;
  }
  assert.equal(js(input.ready), false);
  location.search = "";
  const stop = new AbortController();
  const register = doc.modelContext.registerTool.bind(doc.modelContext);
  const seen = [];
  for (const name of input.names) register({ name, execute(args) {
    seen.push([name, args.topic]);
    return { ok:true, projectId:"test", revision:0 };
  } }, { signal:stop.signal });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(js(input.ready), true);
  await js(input.call);
  assert.deepEqual(seen, [["studio_describe", "geometry"]]);
  await assert.rejects(() => js(input.unsafe));
  if (host) {
    assert.equal(original, doc.modelContext.registerTool);
    const tools = doc.modelContext.getRegisteredTools();
    assert.equal(tools.length, input.names.length);
    const entry = tools.find(t => t.name === "studio_describe");
    assert.equal(entry.origin, location.origin);
    assert.ok(entry.registrationId);
    send({type:"invokeTool", callId:"test", toolName:entry.name, arguments:{topic:"motion"},
      registrationId:entry.registrationId, expectedUrl:location.href});
    await new Promise(resolve => setImmediate(resolve));
    assert.deepEqual(seen.at(-1), ["studio_describe", "motion"]);
    assert.ok(events.some(e => e.type === "invocationResult" && e.ok));
    doc.modelContext.registerTool({name:entry.name, execute() {}});
    assert.equal(js(input.ready), false);
  }
  stop.abort();
  assert.equal(js(input.ready), false);
}
(async () => {
  await run("unavailable", input.url);
  for (const host of [false, true]) {
    await run(host, input.url);
    await run(host, input.url.replace("?new=1",""));
    await run(host, input.url.replace("kinetic-studio","sibling"));
  }
})().catch(err => { console.error(err); process.exitCode = 1; });
"""
        config = dict(
            init=scene.INIT,
            ready=scene.READY,
            names=scene.REQUIRED,
            url=scene.URL,
            call=scene._script([("studio_describe", dict(topic="geometry"))]),
            unsafe=scene._script([("scene_apply", dict(projectId="test"))]),
        )
        bridge = Path(__file__).resolve().parents[2] / "crates/webmcp-bridge-js/src/bridge.js"
        run = subprocess.run(
            ["node", "-e", code, str(bridge)],
            input=json.dumps(config),
            text=True,
            capture_output=True,
            timeout=10,
        )
        self.assertEqual(run.returncode, 0, run.stderr)


if __name__ == "__main__":
    unittest.main()
