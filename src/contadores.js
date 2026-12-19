// Solo con WL_VIS_DEBUG: cuenta cuántas veces la página usa cada mecanismo para despertarse.
(() => {
  if (window.top !== window) return;
  const n = { timeout: 0, intervalo: 0, msgChannel: 0, postMessage: 0, rAF: 0, idle: 0 };
  const envolver = (obj, k, campo) => {
    const o = obj[k];
    if (typeof o !== "function") return;
    obj[k] = function (...a) { n[campo]++; return o.apply(this, a); };
  };
  envolver(window, "setTimeout", "timeout");
  envolver(window, "setInterval", "intervalo");
  envolver(window, "postMessage", "postMessage");
  envolver(window, "requestAnimationFrame", "rAF");
  envolver(window, "requestIdleCallback", "idle");
  envolver(MessagePort.prototype, "postMessage", "msgChannel");
  const oT = window.setTimeout;
  const informe = () => {
    window.ipc.postMessage("cnt:" + document.visibilityState + " " + JSON.stringify(n));
    for (const k in n) n[k] = 0;
    oT(informe, 10000);
  };
  oT(informe, 10000);
})();
