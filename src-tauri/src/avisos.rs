//! Avisos: notificaciones de Plasma y contador de no leídos en la bandeja.
//!
//! Los dos comandos de aquí los llama inject.js desde dentro de WhatsApp.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use notify_rust::Notification;
use tauri::image::Image;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::{BANDEJA, VENTANA, mostrar_ventana};

/// Máximo de notificaciones esperando un clic al mismo tiempo. Cada una
/// ocupa un hilo; pasado este número, igual se muestran, pero el clic ya no
/// abre el chat. Es un tope de seguridad: con el reemplazo por chat y la
/// limpieza al abrir Quimera, en la práctica no se llega.
const MAX_ESPERANDO: usize = 40;

/// Notificaciones de mensajes que siguen en Plasma esperando un clic.
///
/// Plasma no avisa cuando una notificación se esconde (la guarda en el
/// historial con su botón activo), así que sin esto los hilos que esperan
/// el clic se acumularían durante todo el día.
#[derive(Default)]
struct Pendientes {
    /// Chat (la etiqueta que pone WhatsApp) → número de la notificación en
    /// Plasma, para reemplazar en vez de apilar: una notificación por chat.
    por_chat: HashMap<String, u32>,
    /// Número en Plasma → número en inject.js de la notificación más reciente,
    /// para que el clic abra el chat correcto. Cada entrada tiene un hilo
    /// esperando.
    esperando: HashMap<u32, u32>,
}

fn pendientes() -> MutexGuard<'static, Pendientes> {
    static PENDIENTES: OnceLock<Mutex<Pendientes>> = OnceLock::new();
    PENDIENTES
        .get_or_init(Default::default)
        .lock()
        // Si un hilo se cayó con el candado tomado, los datos igual sirven.
        .unwrap_or_else(|envenenado| envenenado.into_inner())
}

/// Muestra una notificación de Plasma por un mensaje nuevo.
///
/// `id` es el número que inject.js le dio a la notificación: si haces clic
/// en ella, se lo devolvemos para que WhatsApp abra ese chat. `etiqueta`
/// identifica el chat: un mensaje nuevo del mismo chat reemplaza la
/// notificación anterior en vez de apilarse.
#[tauri::command]
pub fn notificar(
    app: AppHandle,
    id: u32,
    titulo: String,
    cuerpo: String,
    etiqueta: Option<String>,
) {
    // Mostrar y esperar el clic bloquean: se hace en un hilo aparte.
    std::thread::spawn(move || {
        let etiqueta = etiqueta.filter(|e| !e.is_empty());
        let anterior = etiqueta
            .as_ref()
            .and_then(|e| pendientes().por_chat.get(e).copied());

        let mut notificacion = Notification::new();
        notificacion
            .appname("Quimera")
            .summary(&titulo)
            // Plasma interpreta el texto como HTML: escapamos para que un
            // mensaje con "<" o "&" se vea tal cual.
            .body(&escapar_html(&cuerpo))
            // "default" es la acción de hacer clic en la notificación misma.
            .action("default", "Abrir chat");
        if let Some(numero) = anterior {
            notificacion.id(numero);
        }
        if let Some(ruta) = ruta_icono(&app) {
            notificacion.icon(ruta);
        }

        let Ok(mostrada) = notificacion.show() else {
            return;
        };
        let numero = mostrada.id();

        {
            let mut p = pendientes();
            if let Some(e) = etiqueta {
                p.por_chat.insert(e, numero);
            }
            let ya_hay_hilo = p.esperando.contains_key(&numero);
            if !ya_hay_hilo && p.esperando.len() >= MAX_ESPERANDO {
                return;
            }
            p.esperando.insert(numero, id);
            if ya_hay_hilo {
                // Era un reemplazo: el hilo de antes sigue esperando y ahora
                // abrirá este mensaje, el más nuevo.
                return;
            }
        }

        mostrada.wait_for_action(|accion| {
            if accion == "default" {
                let ultimo = pendientes().esperando.get(&numero).copied();
                mostrar_ventana(&app);
                if let (Some(ventana), Some(ultimo)) = (app.get_webview_window(VENTANA), ultimo) {
                    let _ = ventana.eval(format!("window.__quimeraClic?.({ultimo})"));
                }
            }
        });

        // Clic o cierre: esta notificación ya no espera nada.
        let mut p = pendientes();
        p.esperando.remove(&numero);
        p.por_chat.retain(|_, n| *n != numero);
    });
}

/// Quita de Plasma las notificaciones de mensajes que siguen pendientes.
/// Se llama al abrir Quimera: ya estás mirando los chats.
///
/// La librería no deja cerrar una notificación desde otro hilo, así que
/// mostramos una "nueva" con el mismo número (la reemplaza) y la cerramos.
/// Plasma avisa el cierre y los hilos que esperaban terminan solos.
pub fn cerrar_pendientes() {
    let numeros: Vec<u32> = pendientes().esperando.keys().copied().collect();
    if numeros.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for numero in numeros {
            if let Ok(mango) = Notification::new().appname("Quimera").id(numero).show() {
                mango.close();
            }
        }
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
