// Quimera: WhatsApp Web en una ventana nativa.
// Etapa 1: abrir web.whatsapp.com y poder iniciar sesión con el QR.
// Etapa 2: ícono en la bandeja; cerrar la ventana la esconde en vez de salir.
// Etapa 3: notificaciones de Plasma y contador de no leídos (ver avisos.rs).
// Etapa 4: links al navegador, descargas, recordar la ventana y borrar datos.
// Etapa 5: tema Teto (ver tema.rs), ícono propio, instalación e inicio con el sistema.

mod avisos;
mod navegacion;
mod tema;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_window_state::StateFlags;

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

// Al prender el compu, Quimera parte con este argumento y se queda en la
// bandeja sin mostrar la ventana.
const ARG_ESCONDIDA: &str = "--escondida";

fn main() {
    tauri::Builder::default()
        // Si Quimera ya está abierta (por ejemplo, escondida en la bandeja)
        // y la vuelves a abrir desde el menú, no se crea otra: se muestra
        // la que ya existe. Este plugin tiene que ir primero.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            mostrar_ventana(app);
        }))
        // Para abrir links en tu navegador y mostrar archivos en su carpeta.
        .plugin(tauri_plugin_opener::init())
        // Para preguntarte antes de borrar los datos.
        .plugin(tauri_plugin_dialog::init())
        // Recuerda el tamaño y la posición de la ventana entre sesiones.
        // Todo menos "si estaba visible": si saliste con la ventana
        // escondida, igual queremos que se vea al abrir Quimera.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::all() & !StateFlags::VISIBLE)
                .build(),
        )
        // Iniciar con el sistema: crea (o borra) un acceso en
        // ~/.config/autostart que abre Quimera con --escondida.
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![ARG_ESCONDIDA]),
        ))
        // Los comandos que inject.js puede llamar desde WhatsApp.
        // El permiso para usarlos está en capabilities/whatsapp.json.
        .invoke_handler(tauri::generate_handler![
            avisos::notificar,
            avisos::no_leidos
        ])
        .setup(|app| {
            let url = WHATSAPP_URL.parse().expect("la URL de WhatsApp es válida");
            let app_ventanas = app.handle().clone();
            let escondida = std::env::args().any(|arg| arg == ARG_ESCONDIDA);

            // La ventana se crea aquí (y no en tauri.conf.json) porque
            // carga una página externa y le pasamos el user agent.
            WebviewWindowBuilder::new(app, VENTANA, WebviewUrl::External(url))
                .title("Quimera")
                .inner_size(1100.0, 750.0)
                .min_inner_size(600.0, 450.0)
                .user_agent(USER_AGENT)
                .visible(!escondida)
                .initialization_script(INYECCION)
                .initialization_script(tema::script(app.handle()))
                .on_navigation(navegacion::al_navegar)
                .on_new_window(move |url, _| navegacion::al_pedir_ventana(&app_ventanas, &url))
                .on_download(navegacion::al_descargar)
                .build()?;

            crear_bandeja(app.handle())?;
            Ok(())
        })
        .on_window_event(|ventana, evento| {
            // Al apretar la X no salimos: escondemos la ventana para que
            // WhatsApp siga conectado y lleguen los mensajes.
            // Para salir de verdad está "Salir" en el menú de la bandeja.
            match evento {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = ventana.hide();
                }
                // Si estás mirando Quimera, las notificaciones de mensajes
                // ya no hacen falta.
                WindowEvent::Focused(true) => avisos::cerrar_pendientes(),
                _ => {}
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
    let borrar = MenuItem::with_id(
        app,
        "borrar",
        "Cerrar sesión y borrar datos…",
        true,
        None::<&str>,
    )?;
    let al_iniciar = CheckMenuItem::with_id(
        app,
        "al_iniciar",
        "Iniciar con el sistema",
        true,
        app.autolaunch().is_enabled().unwrap_or(false),
        None::<&str>,
    )?;
    let salir = MenuItem::with_id(app, "salir", "Salir", true, None::<&str>)?;
    let separador = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&alternar, &separador, &al_iniciar, &borrar, &salir])?;

    TrayIconBuilder::with_id(BANDEJA)
        .icon(avisos::icono_app(app))
        .tooltip("Quimera")
        .menu(&menu)
        .on_menu_event(move |app, evento| match evento.id.as_ref() {
            "alternar" => alternar_ventana(app),
            "al_iniciar" => alternar_inicio(app, &al_iniciar),
            "borrar" => borrar_datos(app),
            "salir" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    Ok(())
}

/// Activa o desactiva "Iniciar con el sistema".
///
/// El acceso que se crea apunta al programa que está corriendo: actívalo
/// desde la Quimera instalada, no desde `cargo tauri dev`.
fn alternar_inicio(app: &AppHandle, casilla: &CheckMenuItem<tauri::Wry>) {
    let inicio = app.autolaunch();
    let activado = inicio.is_enabled().unwrap_or(false);
    let _ = if activado {
        inicio.disable()
    } else {
        inicio.enable()
    };
    // La casilla siempre muestra lo que de verdad quedó, aunque algo falle.
    let _ = casilla.set_checked(inicio.is_enabled().unwrap_or(false));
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

/// Borra todo lo que WhatsApp guardó en este computador (sesión, chats,
/// caché) y vuelve a la pantalla del QR. Antes pregunta, por si acaso.
fn borrar_datos(app: &AppHandle) {
    mostrar_ventana(app);
    let app_respuesta = app.clone();
    app.dialog()
        .message(
            "Se borrarán la sesión, los chats y todo lo que WhatsApp guardó en este computador.\n\n\
             Para desvincular Quimera del todo, quítala también en tu teléfono: \
             WhatsApp → Dispositivos vinculados.",
        )
        .title("¿Cerrar sesión y borrar datos?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Borrar todo".into(),
            "Cancelar".into(),
        ))
        .show(move |confirmado| {
            if !confirmado {
                return;
            }
            if let Some(ventana) = app_respuesta.get_webview_window(VENTANA) {
                let _ = ventana.clear_all_browsing_data();
                if let Ok(url) = WHATSAPP_URL.parse() {
                    let _ = ventana.navigate(url);
                }
            }
        });
}
