// Called once by Page.addScriptToEvaluateOnNewDocument in a disposable browser.
// Keep the public site's descriptors for fixture setup and page-only controls.
// Never invoke the WebView2 bridge. The measured Ternlet agent uses its own host.
options => {
  "use strict";
  const { url, app, canvas, required } = options;
  if (window !== window.top || !window.isSecureContext || location.href !== url) return;
  const here = () => location.href === app || location.href === url;

  function install() {
    if (!here()) return;
    const host = !!window.chrome?.webview || !!window.__TERNLET_BRIDGE_INSTALLED__;
    let context = document.modelContext;
    let transport = host ? "ternlet" : "chromium";
    if (host && typeof context?.getRegisteredTools !== "function") return;
    if (!host && typeof context?.registerTool !== "function") {
      context = window.toolManager;
      if (typeof context?.registerTool !== "function") {
        // Chromium without a WebMCP registrar. Same API as the site's tests.
        // Never install this fallback over Ternlet or a rejected registration.
        transport = "test-registrar";
        context = { registerTool() {} };
        Object.defineProperty(document, "modelContext", { value: context, configurable: true });
      }
    }
    const original = context.registerTool;
    if (typeof original !== "function") return;
    const own = Object.hasOwn(context, "registerTool");
    const tools = new Map();
    const registry = () => new Map(context.getRegisteredTools().map(t => [t.name, t]));
    let identity, project;

    function observe(tool, options) {
      // Preserve the actual receiver, arguments, error behavior and return value.
      const result = Reflect.apply(original, this, arguments);
      if (required.includes(tool.name)) {
        Promise.resolve(result).then(() => {
          if (options?.signal?.aborted || typeof tool.execute !== "function") return;
          tools.set(tool.name, { tool, signal: options?.signal });
          if (tools.size === required.length && context.registerTool === observe) {
            if (own) context.registerTool = original;
            else delete context.registerTool;
            if (host) identity = registry();
          }
        }, () => {});
      }
      return result;
    }
    context.registerTool = observe;

    function ready() {
      if (!here() || !document.querySelector(canvas) || tools.size !== required.length ||
          context.registerTool !== original || (host && (!identity || context !== document.modelContext)))
        return false;
      const active = host && registry();
      return required.every(name => {
        if (tools.get(name).signal?.aborted) return false;
        if (!host) return true;
        const entry = active.get(name);
        // v1.22.1 retained descriptor identity, later versions return snapshots.
        return entry?.source === "imperativeDocument" && entry.origin === location.origin &&
          (entry === identity.get(name) || (!!entry.registrationId &&
            entry.registrationId === identity.get(name)?.registrationId));
      });
    }

    async function run(batch) {
      if (!ready()) throw Error("Studio tools not ready");
      const results = [];
      for (const [name, args] of batch) {
        const entry = tools.get(name);
        if (!here() || !entry || entry.signal?.aborted) throw Error("Inactive Studio tool");
        if (["scene_apply", "camera_control", "timeline_control", "motion_define"].includes(name) &&
            (!project || args.projectId !== project)) throw Error("Not the disposable project");
        const data = await entry.tool.execute(args);
        if (data?.ok !== true) throw Error("Studio tool failed: " + name);
        if (!project && name === "scene_inspect" && args.detail === "summary" &&
            data.total === 0 && data.motionCount === 0 && data.revision === 0) project = data.projectId;
        if (project && data.projectId !== project) throw Error("Studio changed projects");
        results.push(data);
      }
      return results;
    }
    Object.defineProperty(window, "__bikeFixture", { value: { ready, run, transport } });
  }
  // Run after host initialization and before the site's deferred module starts.
  if (document.readyState === "loading")
    document.addEventListener("readystatechange", install, { once: true });
  else install();
}
