// WhatsLinux — modo ahorro con la ventana escondida.
// Hace lo que Chrome/Firefox hacen con las pestañas en segundo plano y WebKitGTK no:
//  1) agrupa los temporizadores a como mucho 1 despertar por segundo;
//  2) pausa los AudioContext (WhatsApp deja uno abierto que despierta ~400 veces/s).
// Con la ventana visible no cambia nada.
(() => {
  if (window.__wlAhorro || window.top !== window) return;
  window.__wlAhorro = true;

  const oculta = () => document.visibilityState === "hidden";
  const oT = window.setTimeout.bind(window);
  const oCT = window.clearTimeout.bind(window);
  const oCI = window.clearInterval.bind(window);

  // Retraso alineado al siguiente segundo exacto: todos los temporizadores despiertan juntos.
  const alinear = (ms) => {
    ms = Math.max(0, +ms || 0);
    if (!oculta()) return ms;
    const hastaSegundo = 1000 - (Date.now() % 1000);
    return Math.max(ms, hastaSegundo);
  };

  window.setTimeout = function (fn, ms, ...args) {
    return oT(fn, alinear(ms), ...args);
  };

  // setInterval reconstruido con setTimeout para que cada vuelta respete el estado actual.
  let siguienteId = 1e9;
  const intervalos = new Map();
  const origSetInterval = window.setInterval.bind(window);
  window.setInterval = function (fn, ms, ...args) {
    if (typeof fn !== "function") return origSetInterval(fn, ms, ...args);
    const periodo = Math.max(4, +ms || 0);
    const id = siguienteId++;
    const vuelta = () => {
      if (!intervalos.has(id)) return;
      intervalos.set(id, oT(vuelta, alinear(periodo)));
      fn(...args);
    };
    intervalos.set(id, oT(vuelta, alinear(periodo)));
    return id;
  };
  const limpiar = (id, original) => {
    if (intervalos.has(id)) {
      oCT(intervalos.get(id));
      intervalos.delete(id);
    } else {
      original(id);
    }
  };
  window.clearInterval = (id) => limpiar(id, oCI);
  window.clearTimeout = (id) => limpiar(id, oCT);

  // AudioContext: recordar los que crea la página y pausarlos al esconder.
  const contextos = new Set();
  for (const nombre of ["AudioContext", "webkitAudioContext"]) {
    const Original = window[nombre];
    if (typeof Original !== "function") continue;
    const Envuelto = class extends Original {
      constructor(...a) {
        super(...a);
        contextos.add(new WeakRef(this));
      }
    };
    Object.defineProperty(Envuelto, "name", { value: nombre });
    window[nombre] = Envuelto;
  }
  document.addEventListener("visibilitychange", () => {
    for (const ref of contextos) {
      const c = ref.deref();
      if (!c || c.state === "closed") {
        contextos.delete(ref);
        continue;
      }
      if (oculta()) {
        if (c.state === "running") {
          c.__wlPausado = true;
          c.suspend().catch(() => {});
        }
      } else if (c.__wlPausado) {
        c.__wlPausado = false;
        c.resume().catch(() => {});
      }
    }
  });
})();
