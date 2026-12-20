// Timings only. The real OrbitControls, rendering and tool callbacks stay intact.
(selector => {
  const canvas = document.querySelector(selector);
  if (!canvas) throw Error("Viewport missing");
  const rect = canvas.getBoundingClientRect();
  const gl = canvas.getContext("webgl2");
  const debug = gl?.getExtension("WEBGL_debug_renderer_info");
  const geometry = {
    x: rect.x, y: rect.y, width: rect.width, height: rect.height,
    innerWidth, innerHeight, scale: devicePixelRatio,
    backing: [canvas.width, canvas.height],
    adapter: debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL),
  };
  if (rect.width < 220 || rect.height < 140) throw Error("Viewport too small");
  const raf = [], moves = [], tasks = [], focus = [], resolution = [];
  let running = true;
  function paint(time) {
    if (!running) return;
    raf.push([time, performance.now()]);
    const last = resolution.at(-1);
    if (!last || canvas.width !== last[1] || canvas.height !== last[2])
      resolution.push([time, canvas.width, canvas.height]);
    requestAnimationFrame(paint);
  }
  function pointer(e) {
    if (e.isTrusted && (e.buttons & 1)) {
      const handler = performance.now();
      const samples = e.getCoalescedEvents?.() || [];
      moves.push([handler, (samples.length ? samples : [e]).map(p => [p.timeStamp, p.clientX, p.clientY])]);
    }
  }
  function state() {
    focus.push([performance.now(), document.hasFocus(), document.visibilityState]);
  }
  const obs = new PerformanceObserver(list => {
    for (const e of list.getEntries()) tasks.push([e.startTime, e.duration]);
  });
  const targets = [[window, "focus"], [window, "blur"], [document, "visibilitychange"]];
  obs.observe({type: "longtask"});
  canvas.addEventListener("pointermove", pointer, {passive: true, capture: true});
  for (const [el, ev] of targets) el.addEventListener(ev, state);
  state();
  requestAnimationFrame(paint);
  window.__orbitTest = {
    geometry,
    finish() {
      running = false;
      obs.disconnect();
      canvas.removeEventListener("pointermove", pointer, true);
      for (const [el, ev] of targets) el.removeEventListener(ev, state);
      delete window.__orbitTest;
      return {raf, moves, tasks, focus, resolution};
    },
  };
  return geometry;
})('canvas[aria-label="3D viewport"]')
