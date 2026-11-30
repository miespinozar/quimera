// Quimera: WhatsApp Web en una ventana nativa.
// Etapa 1: abrir web.whatsapp.com y poder iniciar sesión con el QR.

use tauri::{WebviewUrl, WebviewWindowBuilder};

const WHATSAPP_URL: &str = "https://web.whatsapp.com/";

// WhatsApp no reconoce a WebKitGTK (el navegador interno de Tauri en Linux)
// y muestra "navegador no compatible". Nos presentamos como Chrome en Linux.
// Si algún día WhatsApp pide "actualizar el navegador", subir este número.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let url = WHATSAPP_URL.parse().expect("la URL de WhatsApp es válida");

            // La ventana se crea aquí (y no en tauri.conf.json) porque
            // carga una página externa y le pasamos el user agent.
            WebviewWindowBuilder::new(app, "principal", WebviewUrl::External(url))
                .title("Quimera")
                .inner_size(1100.0, 750.0)
                .min_inner_size(600.0, 450.0)
                .user_agent(USER_AGENT)
                .build()?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Quimera");
}
