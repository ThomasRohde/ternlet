import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { webcrypto } from "node:crypto";
import test from "node:test";
import vm from "node:vm";

const script = readFileSync(new URL("../../crates/webmcp-bridge-js/src/local.js", import.meta.url), "utf8");

function load(protocol = "file:", child = false) {
  const page = { document: {}, location: { protocol }, crypto: webcrypto, AbortController,
    setTimeout, clearTimeout, structuredClone };
  page.window = page;
  page.top = child ? {} : page;
  vm.runInNewContext(script, page);
  return page;
}

const tool = execute => ({
  name: "count", description: "Increment counter", inputSchema: { type: "object" }, execute
});

test("registration stays within a single local top-level document", () => {
  for (const other of [load("https:"), load("file:", true)]) {
    assert.equal(other.document.modelContext, undefined);
    assert.equal(other.__ternletLocalDocument, undefined);
  }
  const page = load();
  const api = page.document.modelContext;
  assert.equal(page.__TERNLET_INITIAL_CONFIG__, undefined);
  assert.equal(page.chrome, undefined);
  assert.equal(page.__ternletBridge, undefined);
  assert.deepEqual(Object.keys(api), ["registerTool", "unregisterTool"]);
  assert.ok(Object.isFrozen(api));
  assert.equal(Object.getOwnPropertyDescriptor(page, "__ternletLocalDocument").configurable, false);
});

test("the approved definition is copied and its version expires on replacement or reload", async () => {
  const { document, __ternletLocalDocument: facade } = load();
  const api = document.modelContext;
  const controller = new AbortController();
  const original = tool(args => args.x);
  api.registerTool(original, { signal: controller.signal });
  const first = facade.inspect();
  original.inputSchema.type = "array";
  original.execute = () => 99;
  first.tools[0].description = "mutated";
  assert.equal(facade.inspect().tools[0].inputSchema.type, "object");
  assert.equal(facade.inspect().tools[0].description, "Increment counter");
  assert.equal(await facade.call(first.version, "count", { x: 42 }), "42");
  api.registerTool(tool(() => 43));
  controller.abort();
  await assert.rejects(() => facade.call(first.version, "count", {}), /changed/);
  const next = facade.inspect();
  assert.equal(await facade.call(next.version, "count", {}), "43");
  const second = load();
  second.document.modelContext.registerTool(tool(() => 99));
  await assert.rejects(() => second.__ternletLocalDocument.call(next.version, "count", {}));
  api.unregisterTool("count");
  await assert.rejects(() => facade.call(next.version, "count", {}));
  assert.equal(facade.inspect().tools.length, 0);
});

test("aborted registrations cannot be called, outputs are bounded", async () => {
  const { document, __ternletLocalDocument: facade } = load();
  const controller = new AbortController();
  document.modelContext.registerTool(tool(() => "x".repeat(90000)), { signal: controller.signal });
  const { version } = facade.inspect();
  assert.equal((await facade.call(version, "count", {})).length, 32000);
  controller.abort();
  await assert.rejects(() => facade.call(version, "count", {}));
  document.modelContext.registerTool(tool(() => 0), { signal: controller.signal });
  assert.equal(facade.inspect().tools.length, 0);
});
