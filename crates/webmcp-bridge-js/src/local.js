// Registration only. A local page never joins the browser bridge or sends
// messages to native code. An embedded conversation must explicitly ask the
// native host to inspect this particular top-level document.
(() => {
  "use strict";
  if (location.protocol !== "file:" || window !== window.top) return;
  const nonce = Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-");
  const entries = new Map();
  let generation = 0;
  const version = () => nonce + "." + generation;
  const clone = structuredClone;
  const stringify = JSON.stringify;
  const remove = (name, entry) => {
    if (entry && entries.get(name) === entry) {
      entries.delete(name);
      generation++;
    }
  };
  const registry = Object.freeze({
    registerTool(tool, options = {}) {
      const { name, description, inputSchema, execute } = tool;
      const signal = options?.signal;
      if (signal?.aborted) return;
      if (typeof name !== "string" || !name || typeof description !== "string" ||
          !inputSchema || typeof inputSchema !== "object" || typeof execute !== "function") {
        throw new TypeError("Invalid local WebMCP tool");
      }
      const entry = {
        spec: clone({ name, description, inputSchema }),
        run: execute.bind(tool),
      };
      signal?.addEventListener("abort", () => remove(name, entry), { once: true });
      entries.set(name, entry);
      generation++;
    },
    unregisterTool(name) {
      remove(name, entries.get(name));
    },
  });
  const facade = Object.freeze({
    inspect() {
      return { version: version(), tools: Array.from(entries.values(), e => clone(e.spec)) };
    },
    async call(expected, name, args) {
      const entry = entries.get(name);
      if (!entry || expected !== version()) throw new Error("Local tools changed");
      const abort = new AbortController();
      let timer;
      const timeout = new Promise((_, reject) => {
        timer = setTimeout(() => {
          abort.abort();
          reject(new Error("Tool timed out"));
        }, 15000);
      });
      try {
        const result = await Promise.race([entry.run(args, { signal: abort.signal }), timeout]);
        return stringify(result ?? null).slice(0, 32000);
      } finally {
        clearTimeout(timer);
      }
    },
  });
  Object.defineProperty(document, "modelContext", { value: registry });
  Object.defineProperty(window, "__ternletLocalDocument", { value: facade });
})();
