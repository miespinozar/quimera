//! Avisos: notificaciones de Plasma y contador de no leídos en la bandeja.
//!
//! Los dos comandos de aquí los llama inject.js desde dentro de WhatsApp.

use std::path::PathBuf;
use std::sync::OnceLock;

use notify_rust::Notification;
use tauri::image::Image;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::{BANDEJA, VENTANA, mostrar_ventana};

/// Muestra una notificación de Plasma por un mensaje nuevo.
///
/// `id` es el número que inject.js le dio a la notificación: si haces clic
/// en ella, se lo devolvemos para que WhatsApp abra ese chat.
#[tauri::command]
pub fn notificar(app: AppHandle, id: u32, titulo: String, cuerpo: String) {
    // Esperar el clic bloquea, así que cada notificación vive en su propio hilo.
    std::thread::spawn(move || {
        let mut notificacion = Notification::new();
        notificacion
            .appname("Quimera")
            .summary(&titulo)
            // Plasma interpreta el texto como HTML: escapamos para que un
            // mensaje con "<" o "&" se vea tal cual.
            .body(&escapar_html(&cuerpo))
            // "default" es la acción de hacer clic en la notificación misma.
            .action("default", "Abrir chat");

        if let Some(ruta) = ruta_icono(&app) {
            notificacion.icon(ruta);
        }

        let Ok(mostrada) = notificacion.show() else {
            return;
        };

        mostrada.wait_for_action(|accion| {
            if accion == "default" {
                mostrar_ventana(&app);
                if let Some(ventana) = app.get_webview_window(VENTANA) {
                    let _ = ventana.eval(format!("window.__quimeraClic?.({id})"));
                }
            }
        });
    });
}

/// Avisa que terminó una descarga. Al hacer clic se abre la carpeta con el
/// archivo marcado.
pub fn descarga_lista(app: AppHandle, nombre: String, ruta: PathBuf) {
    std::thread::spawn(move || {
        let mut notificacion = Notification::new();
        notificacion
            .appname("Quimera")
            .summary("Descarga lista")
            .body(&escapar_html(&nombre))
            .action("default", "Mostrar en la carpeta");

        if let Some(icono) = ruta_icono(&app) {
            notificacion.icon(icono);
        }

        let Ok(mostrada) = notificacion.show() else {
            return;
        };

        mostrada.wait_for_action(|accion| {
            if accion == "default" {
                let _ = app.opener().reveal_item_in_dir(&ruta);
            }
        });
    });
}

/// Ruta a un PNG con el ícono de Quimera, para mostrarlo en las notificaciones.
///
/// Plasma necesita el ícono como archivo, así que la primera vez lo copiamos
/// a la caché de la app (~/.cache/app.quimera.desktop/). Si no se puede,
/// la notificación sale igual, solo que sin ícono.
fn ruta_icono(app: &AppHandle) -> Option<&'static str> {
    static RUTA: OnceLock<Option<String>> = OnceLock::new();
    RUTA.get_or_init(|| {
        let carpeta = app.path().app_cache_dir().ok()?;
        std::fs::create_dir_all(&carpeta).ok()?;
        let ruta = carpeta.join("icono.png");
        std::fs::write(&ruta, include_bytes!("../icons/128x128.png")).ok()?;
        ruta.to_str().map(str::to_owned)
    })
    .as_deref()
}

/// Actualiza la bandeja y el título de la ventana con los chats sin leer.
#[tauri::command]
pub fn no_leidos(app: AppHandle, cantidad: u32) {
    let (titulo, tooltip) = match cantidad {
        0 => ("Quimera".to_string(), "Quimera".to_string()),
        1 => (
            "(1) Quimera".to_string(),
            "Quimera: 1 chat sin leer".to_string(),
        ),
        n => (
            format!("({n}) Quimera"),
            format!("Quimera: {n} chats sin leer"),
        ),
    };

    if let Some(bandeja) = app.tray_by_id(BANDEJA) {
        let base = icono_app(&app);
        let icono = if cantidad > 0 { con_punto(&base) } else { base };
        let _ = bandeja.set_icon(Some(icono));
        let _ = bandeja.set_tooltip(Some(&tooltip));
    }
    if let Some(ventana) = app.get_webview_window(VENTANA) {
        let _ = ventana.set_title(&titulo);
    }
}

/// El ícono de la app (el de tauri.conf.json), como imagen que podemos editar.
pub fn icono_app(app: &AppHandle) -> Image<'static> {
    app.default_window_icon()
        .cloned()
        .expect("tauri.conf.json define los íconos de la app")
        .to_owned()
}

/// Copia del ícono con un punto verde menta arriba a la derecha (hay no leídos).
/// Verde y no amarillo, para que no se pierda encima del cuerno.
fn con_punto(base: &Image<'_>) -> Image<'static> {
    let (ancho, alto) = (base.width(), base.height());
    let mut pixeles = base.rgba().to_vec();

    let lado = ancho.min(alto) as f32;
    let (centro_x, centro_y) = (lado * 0.78, lado * 0.22);
    let radio = lado * 0.22;
    let borde = lado * 0.05;

    for y in 0..alto {
        for x in 0..ancho {
            let dx = x as f32 + 0.5 - centro_x;
            let dy = y as f32 + 0.5 - centro_y;
            let distancia = (dx * dx + dy * dy).sqrt();
            let color = if distancia <= radio - borde {
                [0x3d, 0xdc, 0x97, 0xff] // verde menta
            } else if distancia <= radio {
                [0xff, 0xff, 0xff, 0xff] // borde blanco, para que se vea sobre el rojo
            } else {
                continue;
            };
            let i = ((y * ancho + x) * 4) as usize;
            pixeles[i..i + 4].copy_from_slice(&color);
        }
    }

    Image::new_owned(pixeles, ancho, alto)
}

fn escapar_html(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn escapa_lo_que_plasma_tomaria_como_html() {
        assert_eq!(
            escapar_html("a < b && c > d"),
            "a &lt; b &amp;&amp; c &gt; d"
        );
        assert_eq!(escapar_html("hola 💕"), "hola 💕");
    }

    #[test]
    fn el_punto_pinta_la_esquina_y_no_el_centro() {
        let lado = 64;
        let rojo = [0xc8, 0x32, 0x4a, 0xff];
        let base = Image::new_owned(rojo.repeat(lado * lado), lado as u32, lado as u32);
        let marcado = con_punto(&base);
        let pixel = |x: usize, y: usize| {
            let i = (y * lado + x) * 4;
            marcado.rgba()[i..i + 4].to_vec()
        };

        assert_eq!(pixel(50, 14), vec![0x3d, 0xdc, 0x97, 0xff]); // centro del punto
        assert_eq!(pixel(32, 40), rojo.to_vec()); // centro del ícono, sin tocar
        assert_eq!(pixel(2, 62), rojo.to_vec()); // esquina contraria, sin tocar
    }
}
