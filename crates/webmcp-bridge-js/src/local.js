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
  const pending = new Map();
  const changed = () => {
    generation++;
    // Abort handlers can register tools or start fresh calls synchronously.
    for (const stop of Array.from(pending.values())) stop("Local tools changed");
  };
  const remove = (name, entry) => {
    if (entry && entries.get(name) === entry) {
      entries.delete(name);
      changed();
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
      changed();
    },
    unregisterTool(name) {
      remove(name, entries.get(name));
    },
  });
  const facade = Object.freeze({
    inspect() {
      return { version: version(), tools: Array.from(entries.values(), e => clone(e.spec)) };
    },
    cancel(invocationId) {
      return pending.get(invocationId)?.("Tool cancelled") ?? false;
    },
    async call(expected, name, args, invocationId) {
      const entry = entries.get(name);
      if (!entry || expected !== version()) throw new Error("Local tools changed");
      if (typeof invocationId !== "string" || !invocationId || pending.has(invocationId)) {
        throw new Error("Invalid or duplicate local invocation ID");
      }
      const abort = new AbortController();
      let timer, stopped;
      try {
        const result = await new Promise((resolve, reject) => {
          const stop = reason => {
            if (stopped) return false;
            stopped = new Error(reason);
            reject(stopped);
            abort.abort();
            return true;
          };
          pending.set(invocationId, stop);
          timer = setTimeout(() => stop("Tool timed out"), 15000);
          // Keep the outer promise cancellable even when a tool ignores its signal.
          Promise.resolve(entry.run(args, { signal: abort.signal })).then(resolve, reject);
        });
        if (stopped) throw stopped;
        const output = stringify(result ?? null).slice(0, 32000);
        // Page-defined getters and toJSON can also revoke the registration.
        if (stopped) throw stopped;
        return output;
      } finally {
        clearTimeout(timer);
        pending.delete(invocationId);
      }
    },
  });
  Object.defineProperty(document, "modelContext", { value: registry });
  Object.defineProperty(window, "__ternletLocalDocument", { value: facade });
})();
