import test from "node:test";
import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";
import { startAskProvider } from "./ask-provider.mjs";

async function setup(t) {
  const { ready, close } = await startAskProvider();
  t.after(close);
  const state = async () => (await fetch(ready.control + "/state")).json();
  const body = {
    model: ready.model, messages: [],
    tools: ["ternlet_help_read", "ternlet_help_search"].map(name => ({ function: { name } })),
  };
  const send = async (message, signal) => {
    body.messages.push(message);
    return fetch(ready.baseUrl + "/chat/completions", {
      method: "POST", headers: { "content-type": "application/json" }, signal,
      body: JSON.stringify(body),
    });
  };
  async function next(message) {
    const reply = (await (await send(message)).json()).choices[0].message;
    body.messages.push(reply);
    return reply;
  }
  const question = text => ({ role: "user", content: "[Instructions]\nHandbook\n\n" + text });
  return { body, state, send, next, question };
}

test("the controlled provider asks for search and read, then cites the canonical article", async t => {
  const { next, state, question } = await setup(t);
  const search = (await next(question("How do I review permissions?"))).tool_calls[0];
  assert.equal(search.function.name, "ternlet_help_search");
  assert.equal(JSON.parse(search.function.arguments).query, "How do I review permissions?");
  const article = { id: "agents/permissions", title: "Permissions", url: "ternlet://help/agents/permissions" };
  const result = (call, value) => ({ role: "tool", tool_call_id: call.id, content: JSON.stringify(value) });
  const read = (await next(result(search, { version: "fixture", results: [article] }))).tool_calls[0];
  assert.equal(read.function.name, "ternlet_help_read");
  assert.equal(JSON.parse(read.function.arguments).article, article.id);
  const answer = await next(result(read, { ...article, content: "Article body" }));
  assert.ok(answer.content.includes(article.url));
  assert.equal((await state()).read, 1);
});

test("the fixture detects accidental browser access and rejects unrelated tab data", async t => {
  const { body, send, question, state } = await setup(t);
  assert.equal((await send(question("unrelated-fixture-tab"))).status, 400);
  body.messages.length = 0;
  body.tools.push({ function: { name: "browser_list_tabs" } });
  assert.equal((await send(question("permissions"))).status, 400);
  assert.equal((await state()).rejected, 2);
});

test("outage and cancellation can be exercised without disclosing a question in /state", async t => {
  const { body, send, state, question } = await setup(t);
  assert.equal((await send(question("fixture fail"))).status, 503);
  body.messages.length = 0;
  const controller = new AbortController();
  const response = send(question("fixture wait"), controller.signal);
  async function until(field) {
    for (let attempt = 0; attempt < 100; attempt++) {
      if ((await state())[field] === 1) return;
      await delay(25);
    }
    assert.fail("Expected " + field);
  }
  await until("waiting");
  controller.abort();
  await assert.rejects(response, { name: "AbortError" });
  await until("closed");
  assert.equal((await state()).waiting, 0);
  assert.ok(Object.values(await state()).every(Number.isInteger));
});
