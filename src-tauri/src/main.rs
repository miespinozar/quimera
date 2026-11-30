// Quimera: WhatsApp Web en una ventana nativa.
// Etapa 1: abrir web.whatsapp.com y poder iniciar sesión con el QR.
// Etapa 2: ícono en la bandeja; cerrar la ventana la esconde en vez de salir.
// Etapa 3: notificaciones de Plasma y contador de no leídos (ver avisos.rs).

mod avisos;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const WHATSAPP_URL: &str = "https://web.whatsapp.com/";

// WhatsApp no reconoce a WebKitGTK (el navegador interno de Tauri en Linux)
// y muestra "navegador no compatible". Nos presentamos como Chrome en Linux.
// Si algún día WhatsApp pide "actualizar el navegador", subir este número.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

// Nombres internos, para encontrar la ventana y la bandeja desde cualquier parte.
const VENTANA: &str = "principal";
const BANDEJA: &str = "bandeja";

// El script que se mete en WhatsApp. `include_str!` lo copia dentro del
// programa al compilar, así no hay que distribuir el .js aparte.
const INYECCION: &str = include_str!("../inject.js");

fn main() {
    tauri::Builder::default()
        // Si Quimera ya está abierta (por ejemplo, escondida en la bandeja)
        // y la vuelves a abrir desde el menú, no se crea otra: se muestra
        // la que ya existe. Este plugin tiene que ir primero.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            mostrar_ventana(app);
        }))
        // Los comandos que inject.js puede llamar desde WhatsApp.
        // El permiso para usarlos está en capabilities/whatsapp.json.
        .invoke_handler(tauri::generate_handler![
            avisos::notificar,
            avisos::no_leidos
        ])
        .setup(|app| {
            let url = WHATSAPP_URL.parse().expect("la URL de WhatsApp es válida");

            // La ventana se crea aquí (y no en tauri.conf.json) porque
            // carga una página externa y le pasamos el user agent.
            WebviewWindowBuilder::new(app, VENTANA, WebviewUrl::External(url))
                .title("Quimera")
                .inner_size(1100.0, 750.0)
                .min_inner_size(600.0, 450.0)
                .user_agent(USER_AGENT)
                .initialization_script(INYECCION)
                .build()?;

            crear_bandeja(app.handle())?;
            Ok(())
        })
        .on_window_event(|ventana, evento| {
            // Al apretar la X no salimos: escondemos la ventana para que
            // WhatsApp siga conectado y lleguen los mensajes.
            // Para salir de verdad está "Salir" en el menú de la bandeja.
            if let WindowEvent::CloseRequested { api, .. } = evento {
                api.prevent_close();
                let _ = ventana.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Quimera");
}

/// Crea el ícono de la bandeja con su menú.
///
/// En Linux, Tauri no recibe los clics sobre el ícono (es una limitación de
/// la bandeja de Linux), así que todo se hace desde el menú: cualquier clic
/// sobre el ícono lo abre.
fn crear_bandeja(app: &AppHandle) -> tauri::Result<()> {
    let alternar = MenuItem::with_id(app, "alternar", "Mostrar / esconder", true, None::<&str>)?;
    let salir = MenuItem::with_id(app, "salir", "Salir", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&alternar, &salir])?;

    TrayIconBuilder::with_id(BANDEJA)
        .icon(avisos::icono_app(app))
        .tooltip("Quimera")
        .menu(&menu)
        .on_menu_event(|app, evento| match evento.id.as_ref() {
            "alternar" => alternar_ventana(app),
            "salir" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    Ok(())
}

/// Si la ventana está a la vista la esconde; si no, la muestra.
fn alternar_ventana(app: &AppHandle) {
    let Some(ventana) = app.get_webview_window(VENTANA) else {
        return;
    };
    if ventana.is_visible().unwrap_or(false) {
        let _ = ventana.hide();
    } else {
        mostrar_ventana(app);
    }
}

/// Muestra la ventana, la saca de minimizada y la pone al frente.
fn mostrar_ventana(app: &AppHandle) {
    if let Some(ventana) = app.get_webview_window(VENTANA) {
        let _ = ventana.show();
        let _ = ventana.unminimize();
        let _ = ventana.set_focus();
    }
}
