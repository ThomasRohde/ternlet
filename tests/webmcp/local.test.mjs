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
  assert.equal(await facade.call(first.version, "count", { x: 42 }, "request"), "42");
  api.registerTool(tool(() => 43));
  controller.abort();
  await assert.rejects(() => facade.call(first.version, "count", {}, "request"), /changed/);
  const next = facade.inspect();
  assert.equal(await facade.call(next.version, "count", {}, "request"), "43");
  const second = load();
  second.document.modelContext.registerTool(tool(() => 99));
  await assert.rejects(() => second.__ternletLocalDocument.call(next.version, "count", {}, "request"));
  api.unregisterTool("count");
  await assert.rejects(() => facade.call(next.version, "count", {}, "request"));
  assert.equal(facade.inspect().tools.length, 0);
});

test("aborted registrations cannot be called, outputs are bounded", async () => {
  const { document, __ternletLocalDocument: facade } = load();
  const controller = new AbortController();
  document.modelContext.registerTool(tool(() => "x".repeat(90000)), { signal: controller.signal });
  const { version } = facade.inspect();
  assert.equal((await facade.call(version, "count", {}, "request")).length, 32000);
  controller.abort();
  await assert.rejects(() => facade.call(version, "count", {}, "request"));
  document.modelContext.registerTool(tool(() => 0), { signal: controller.signal });
  assert.equal(facade.inspect().tools.length, 0);
});

test("only the exact in-flight ID is cancelled, even when execution ignores abort", async () => {
  const { document, __ternletLocalDocument: facade } = load();
  const calls = new Map();
  document.modelContext.registerTool(tool((args, { signal }) => new Promise(resolve => {
    calls.set(args.key, { signal, resolve });
  })));
  const { version } = facade.inspect();
  const start = key => facade.call(version, "count", { key }, key);
  await assert.rejects(() => start(""), /invocation ID/);
  await assert.rejects(() => start(undefined), /invocation ID/);
  const a = start("a");
  const b = start("ab");
  await assert.rejects(() => start("a"), /duplicate/);
  assert.equal(facade.cancel("A"), false);
  assert.equal(facade.cancel("a"), true);
  assert.equal(facade.cancel("a"), false);
  assert.equal(calls.get("a").signal.aborted, true);
  assert.equal(calls.get("ab").signal.aborted, false);
  await assert.rejects(a, /cancelled/);
  calls.get("a").resolve("stale");
  calls.get("ab").resolve(9);
  assert.equal(await b, "9");
  assert.equal(facade.cancel("ab"), false);
});

test("any registry change aborts pending invocations and suppresses late replies", async () => {
  for (const change of ["add", "replace", "unregister", "abort"]) {
    const { document, __ternletLocalDocument: facade } = load();
    const api = document.modelContext;
    const controller = new AbortController();
    const running = [];
    api.registerTool(tool((_, { signal }) => new Promise(resolve => {
      running.push(signal);
      signal.addEventListener("abort", () => resolve("stale"));
    })), { signal: controller.signal });
    const { version } = facade.inspect();
    const a = facade.call(version, "count", {}, "first");
    const b = facade.call(version, "count", {}, "second");
    if (change === "add") api.registerTool({ ...tool(() => 1), name: "other" });
    if (change === "replace") api.registerTool(tool(() => 2));
    if (change === "unregister") api.unregisterTool("count");
    if (change === "abort") controller.abort();
    assert.equal(running.length, 2);
    assert.ok(running.every(signal => signal.aborted));
    await assert.rejects(a, /changed/);
    await assert.rejects(b, /changed/);
    assert.equal(facade.cancel("first"), false);
  }
});

test("revocation during output serialization prevents returning stale content", async () => {
  const { document, __ternletLocalDocument: facade } = load();
  document.modelContext.registerTool(tool(() => ({
    toJSON() {
      document.modelContext.unregisterTool("count");
      return "stale";
    }
  })));
  const { version } = facade.inspect();
  await assert.rejects(facade.call(version, "count", {}, "one"), /changed/);
  assert.equal(facade.cancel("one"), false);
});

test("timeout aborts a pending call and releases the invocation", async () => {
  const page = load();
  let fire, signal, cleared;
  page.setTimeout = (callback, ms) => {
    assert.equal(ms, 15000);
    fire = callback;
    return 17;
  };
  page.clearTimeout = id => { cleared = id; };
  page.document.modelContext.registerTool(tool((_, context) => {
    signal = context.signal;
    return new Promise(() => {});
  }));
  const facade = page.__ternletLocalDocument;
  const call = facade.call(facade.inspect().version, "count", {}, "one");
  fire();
  await assert.rejects(call, /timed out/);
  assert.equal(signal.aborted, true);
  assert.equal(cleared, 17);
  assert.equal(facade.cancel("one"), false);
});
