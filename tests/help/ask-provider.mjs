// Offline Chat Completions fixture. It captures counts only. No account,
// prompt files, request logs, real model or outside network needed.
import { createServer } from "node:http";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";

const host = "127.0.0.1";
const search = "ternlet_help_search";
const read = "ternlet_help_read";
const root = "ternlet://help/";
const canary = "unrelated-fixture-tab";

function send(res, status, value) {
  res.writeHead(status, { "content-type": "application/json", "cache-control": "no-store" });
  res.end(JSON.stringify(value));
}

function completion(res, message) {
  send(res, 200, { choices: [{ message: { role: "assistant", ...message } }] });
}

function call(res, name, args) {
  completion(res, { tool_calls: [{ type: "function", id: name,
    function: { name, arguments: JSON.stringify(args) } }] });
}

function respond(body, res, stats) {
  const { model, messages, tools = [] } = body;
  const user = messages.filter(m => m.role === "user");
  const prompt = user[0]?.content;
  const allowed = tools.map(t => t.function.name).sort().join() === [read, search].join();
  if (model !== "fixture" || user.length !== 1 || typeof prompt !== "string"
      || JSON.stringify(body).includes(canary) || prompt.includes("[Browser context.")
      || (tools.length && !allowed)) {
    stats.rejected++;
    return send(res, 400, { error: { message: "Expected an isolated Help question." } });
  }
  const question = prompt.trim().split("\n\n").at(-1).trim();
  const last = messages.at(-1);
  if (last.role === "user") {
    stats.started++;
    if (/^fixture fail$/i.test(question)) {
      stats.failed++;
      return send(res, 503, { error: { message: "Controlled provider outage." } });
    }
    if (/^fixture wait$/i.test(question)) {
      stats.waiting++;
      res.once("close", () => { stats.waiting--; stats.closed++; });
      return;
    }
    if (!tools.length) {
      stats.plain++;
      return completion(res, { content: "Tools are off. See the offline handbook at ternlet://help/getting-started" });
    }
    return call(res, search, { query: question.slice(0, 200) });
  }
  const data = JSON.parse(last.content);
  if (last.tool_call_id === search) {
    stats.searched++;
    const hit = data.results[0];
    if (!hit) return completion(res, { content: "Try a shorter search in ternlet://help/getting-started" });
    if (!data.version || hit.url !== root + hit.id) throw Error();
    return call(res, read, { article: hit.id });
  }
  if (last.tool_call_id !== read || !data.content || !data.title || data.url !== root + data.id) throw Error();
  stats.read++;
  const tip = data.id === "agents/permissions"
    ? "Open the shield beside Send to check the permission mode for this chat. Choose Manage permissions to review your settings."
    : data.summary;
  return completion(res, { content: tip + "\n\n" + data.url });
}

export async function startAskProvider() {
  const stats = { started: 0, searched: 0, read: 0, failed: 0, waiting: 0, closed: 0, rejected: 0, plain: 0 };
  const server = createServer(async (req, res) => {
    try {
      if (req.headers.host !== host + ":" + server.address()?.port || req.headers.origin || req.headers.authorization) {
        return send(res, 403, {});
      }
      if (req.method === "GET" && req.url === "/state") return send(res, 200, stats);
      if (req.method !== "POST") return send(res, 405, {});
      if (req.url === "/shutdown") {
        res.once("finish", close);
        return send(res, 200, { stopped: true });
      }
      if (req.url !== "/v1/chat/completions") return send(res, 404, {});
      if (!req.headers["content-type"]?.startsWith("application/json")) return send(res, 415, {});
      const chunks = [];
      let size = 0;
      for await (const chunk of req) {
        if ((size += chunk.length) > 500_000) return send(res, 413, {});
        chunks.push(chunk);
      }
      respond(JSON.parse(Buffer.concat(chunks).toString("utf8")), res, stats);
    } catch {
      if (!res.headersSent) send(res, 400, { error: { message: "Invalid fixture request or handbook result." } });
    }
  });
  function close() {
    server.close();
    server.closeAllConnections();
  }
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, host, resolve);
  });
  const control = "http://" + host + ":" + server.address().port;
  const ready = { control, baseUrl: control + "/v1", model: "fixture", apiKey: "" };
  return { ready, close };
}

if (import.meta.main) {
  const directory = process.argv[2];
  if (!directory) throw Error("Provide a new isolated runtime directory.");
  const { ready, close } = await startAskProvider();
  try {
    await mkdir(directory, { recursive: true });
    if (process.argv.includes("--profile")) {
      const profiles = join(directory, "Ternlet", "Profiles");
      await mkdir(profiles, { recursive: true });
      const profile = join(profiles, "Default");
      await mkdir(profile);
      const { baseUrl, model, apiKey } = ready;
      const settings = { selectedAgent: "directApi", directApi: { baseUrl, model, apiKey },
        edgeImportDismissed: true, restoreSession: true, autoUpdate: { autoCheck: false } };
      const tabs = [{ url: "ternlet://help", title: "Ternlet Help" },
        { url: "ternlet://playground", title: canary }];
      await writeFile(join(profile, "settings.json"), JSON.stringify(settings), { flag: "wx" });
      await writeFile(join(profile, "session.json"), JSON.stringify({ activeIndex: 0, tabs }), { flag: "wx" });
    }
    await writeFile(join(directory, "ready.json"), JSON.stringify(ready), { flag: "wx" });
    process.once("SIGINT", close);
    process.once("SIGTERM", close);
  } catch (error) {
    close();
    throw error;
  }
}
