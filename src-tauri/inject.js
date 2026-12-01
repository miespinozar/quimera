// inject.js: se mete en web.whatsapp.com antes de que cargue la página.
//
// 1. Reemplaza las notificaciones del navegador por las de Plasma (vía Rust).
// 2. Mira el título de la pestaña ("(3) WhatsApp") para saber cuántos
//    chats sin leer hay y avisarle a Rust, que actualiza la bandeja.
(() => {
  if (window.__quimera) return;
  window.__quimera = true;

  // Puente hacia Rust. Si algo falla, que no rompa WhatsApp.
  const invocar = (comando, args) =>
    window.__TAURI_INTERNALS__?.invoke(comando, args).catch(() => {});

  // ── Notificaciones ────────────────────────────────────────────────

  // Notificaciones que siguen "vivas", para poder avisarle a WhatsApp
  // cuando haces clic en una (así abre el chat correcto).
  const activas = new Map();
  let siguienteId = 1;

  class NotificacionQuimera extends EventTarget {
    // Le decimos a WhatsApp que el permiso ya está dado.
    static permission = "granted";
    static maxActions = 0;
    static requestPermission(callback) {
      callback?.("granted");
      return Promise.resolve("granted");
    }

    constructor(titulo, opciones = {}) {
      super();
      this.title = titulo;
      this.body = opciones.body ?? "";
      this.tag = opciones.tag ?? "";
      this.icon = opciones.icon ?? "";
      this.data = opciones.data ?? null;
      this.silent = opciones.silent ?? false;
      this.onclick = this.onclose = this.onshow = this.onerror = null;

      this.id = siguienteId++;
      activas.set(this.id, this);
      // `etiqueta` identifica el chat: Quimera muestra una notificación por
      // chat y la va reemplazando, en vez de apilar una por mensaje.
      invocar("notificar", { id: this.id, titulo, cuerpo: this.body, etiqueta: this.tag });
      setTimeout(() => this._emitir("show"), 0);
    }

    close() {
      if (activas.delete(this.id)) this._emitir("close");
    }

    // Llama a `onclick`/`onshow`/... y también a los addEventListener.
    _emitir(tipo) {
      const evento = new Event(tipo);
      this[`on${tipo}`]?.call(this, evento);
      this.dispatchEvent(evento);
    }
  }

  Object.defineProperty(window, "Notification", {
    value: NotificacionQuimera,
    writable: true,
    configurable: true,
  });

  // WhatsApp también pregunta el permiso por esta otra vía.
  const consultarPermiso = navigator.permissions?.query?.bind(navigator.permissions);
  if (consultarPermiso) {
    navigator.permissions.query = (descriptor) =>
      descriptor?.name === "notifications"
        ? Promise.resolve({
            name: "notifications",
            state: "granted",
            onchange: null,
            addEventListener() {},
            removeEventListener() {},
          })
        : consultarPermiso(descriptor);
  }

  // Rust llama a esto cuando haces clic en una notificación de Plasma.
  window.__quimeraClic = (id) => {
    const notificacion = activas.get(id);
    if (!notificacion) return;
    notificacion._emitir("click");
    notificacion.close();
  };

  // ── Contador de no leídos ─────────────────────────────────────────

  let ultimaCantidad = -1;

  const revisarTitulo = () => {
    const coincidencia = document.title.match(/^\((\d+)\)/);
    const cantidad = coincidencia ? Number(coincidencia[1]) : 0;
    if (cantidad !== ultimaCantidad) {
      ultimaCantidad = cantidad;
      invocar("no_leidos", { cantidad });
    }
  };

  // El <title> todavía no existe cuando corre este script: observamos
  // todo el documento y revisamos cada vez que algo cambia.
  new MutationObserver(revisarTitulo).observe(document, {
    subtree: true,
    childList: true,
    characterData: true,
  });
})();
