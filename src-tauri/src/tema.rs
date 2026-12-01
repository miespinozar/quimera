//! Tema Teto: colores rojos para WhatsApp y, si existe, tu Teto chibi.
//!
//! La imagen NO viene con Quimera (es arte de otra persona): se lee de
//! ~/.config/quimera/teto.png en tu compu. Si no está, el tema funciona igual.

use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tauri::{AppHandle, Manager};

const CSS: &str = include_str!("../tema.css");

/// Dónde Quimera busca la imagen de la esquina.
fn ruta_imagen(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .config_dir()
            .ok()?
            .join("quimera")
            .join("teto.png"),
    )
}

/// La imagen como `data:` URL, lista para usar dentro de la página.
fn imagen_en_linea(app: &AppHandle) -> Option<String> {
    let bytes = std::fs::read(ruta_imagen(app)?).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

/// El script que pone el tema dentro de WhatsApp.
///
/// El CSS y la imagen van como texto JSON, así ningún carácter raro
/// (comillas, saltos de línea) puede romper el JavaScript.
pub fn script(app: &AppHandle) -> String {
    let css = serde_json::to_string(CSS).expect("un texto siempre se convierte a JSON");
    let imagen = serde_json::to_string(&imagen_en_linea(app)).expect("idem");

    format!(
        r#"(() => {{
  const css = {css};
  const imagen = {imagen};

  const poner = () => {{
    if (!document.getElementById("quimera-tema")) {{
      const estilo = document.createElement("style");
      estilo.id = "quimera-tema";
      estilo.textContent = css;
      document.head.append(estilo);
    }}
    if (imagen && !document.getElementById("quimera-teto")) {{
      const teto = document.createElement("img");
      teto.id = "quimera-teto";
      teto.src = imagen;
      teto.alt = "";
      document.body.append(teto);
    }}
  }};

  // ¿Hay un chat abierto? WhatsApp pone la lista en #side y el chat en #main.
  // Si hay lista pero no chat, estás en la pantalla de bienvenida: ahí la
  // Teto sale grande y centrada en el panel derecho; si no, chiquita en la esquina.
  const acomodar = () => {{
    const teto = document.getElementById("quimera-teto");
    if (!teto) return;
    const lista = document.getElementById("side");
    const bienvenida = lista && !document.getElementById("main");
    // Con un chat abierto va en la barra de íconos de la izquierda, en el
    // hueco entre los íconos de arriba y los de abajo.
    const arriba = document.querySelector('[data-testid="navbar-primary-section"]');
    const abajo = document.querySelector('[data-testid="navbar-footer-section"]');
    const enBarra = !bienvenida && arriba && abajo;

    teto.classList.toggle("bienvenida", Boolean(bienvenida));
    teto.classList.toggle("barra", Boolean(enBarra));

    if (bienvenida) {{
      const borde = lista.getBoundingClientRect().right;
      teto.style.left = `${{borde + (window.innerWidth - borde) / 2}}px`;
      teto.style.top = "";
    }} else if (enBarra) {{
      const a = arriba.getBoundingClientRect();
      const b = abajo.getBoundingClientRect();
      teto.style.left = `${{a.left + a.width / 2}}px`;
      teto.style.top = `${{(a.bottom + b.top) / 2}}px`;
    }} else {{
      // Si WhatsApp cambia y no encontramos la barra: a la esquina.
      teto.style.left = "";
      teto.style.top = "";
    }}
  }};

  // WhatsApp cambia la página muchísimas veces por segundo: juntamos todos
  // esos cambios y acomodamos una sola vez por cuadro.
  let pendiente = false;
  const pedirAcomodo = () => {{
    if (pendiente) return;
    pendiente = true;
    requestAnimationFrame(() => {{
      pendiente = false;
      acomodar();
    }});
  }};

  new MutationObserver(pedirAcomodo).observe(document, {{ childList: true, subtree: true }});
  window.addEventListener("resize", pedirAcomodo);

  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", poner);
  }} else {{
    poner();
  }}
}})();"#
    )
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn el_css_cambia_el_acento_de_whatsapp() {
        assert!(super::CSS.contains("--WDS-accent"));
        assert!(super::CSS.contains("--outgoing-background"));
    }
}
