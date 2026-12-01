//! Navegación: qué se abre dentro de Quimera y qué se manda afuera.
//!
//! - Los links de los chats se abren en tu navegador, no dentro de Quimera.
//! - Los archivos que descargas de WhatsApp van a ~/Descargas.

use std::path::Path;

use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{AppHandle, Manager, Url, Webview, Wry};
use tauri_plugin_opener::OpenerExt;

use crate::avisos;

/// El sitio que se carga dentro de Quimera.
const SITIO: &str = "web.whatsapp.com";

/// Dominio de las piezas internas de WhatsApp (el visor de PDF, la caché…).
/// Se cargan como mini páginas (iframes) dentro de WhatsApp.
const PIEZAS_INTERNAS: &str = ".whatsapp.net";

/// ¿Es WhatsApp o una de sus piezas internas, por https?
fn es_de_whatsapp(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| host == SITIO || host.ends_with(PIEZAS_INTERNAS))
}

/// ¿Esta dirección se puede cargar dentro de Quimera?
///
/// Pasan WhatsApp, sus piezas internas y lo mínimo que la página necesita:
/// - `blob:` creados por WhatsApp (archivos que arma la página misma),
/// - `about:blank` y `about:srcdoc` (mini páginas vacías o escritas a mano).
///
/// `data:` y cualquier otro `about:` no: pueden ser páginas completas
/// armadas con código, y WhatsApp no las necesita.
pub fn se_queda_adentro(url: &Url) -> bool {
    match url.scheme() {
        "https" => es_de_whatsapp(url),
        // Un blob lleva adentro el origen que lo creó: blob:https://web.whatsapp.com/…
        "blob" => url
            .path()
            .parse::<Url>()
            .is_ok_and(|origen| es_de_whatsapp(&origen)),
        "about" => matches!(url.path(), "blank" | "srcdoc"),
        _ => false,
    }
}

/// ¿Esta dirección es segura para pasársela al sistema?
///
/// Un link en un chat lo puede mandar cualquiera, así que solo abrimos
/// páginas web y correos. Nada de `file:` ni otros esquemas raros que
/// podrían abrir programas de tu compu.
pub fn se_puede_abrir_afuera(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https" | "mailto")
}

/// Abre la dirección en tu navegador (o en tu programa de correo).
pub fn abrir_afuera(app: &AppHandle, url: &Url) {
    if se_puede_abrir_afuera(url) {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// Cuando algo quiere cargarse dentro de Quimera: la página entera o una
/// mini página (iframe). Devuelve `true` para dejarlo pasar.
///
/// Lo que no es de WhatsApp se bloquea en silencio. NO lo mandamos al
/// navegador: aquí también llegan los iframes que WhatsApp carga solo, y se
/// te abrirían pestañas sin que tocaras nada. Los links que sí tocas llegan
/// por `al_pedir_ventana`.
pub fn al_navegar(url: &Url) -> bool {
    se_queda_adentro(url)
}

/// Cuando la página quiere abrir una ventana nueva (los links de los chats
/// usan `target="_blank"`). Nunca creamos otra ventana: va al navegador.
pub fn al_pedir_ventana(app: &AppHandle, url: &Url) -> NewWindowResponse<Wry> {
    abrir_afuera(app, url);
    NewWindowResponse::Deny
}

/// ¿El archivo queda directo dentro de la carpeta de descargas, con un
/// nombre normal? Nada de subcarpetas, `../` ni archivos ocultos (`.algo`).
pub fn descarga_segura(destino: &Path, carpeta: &Path) -> bool {
    destino.parent() == Some(carpeta)
        && destino
            .file_name()
            .and_then(|nombre| nombre.to_str())
            .is_some_and(|nombre| !nombre.is_empty() && !nombre.starts_with('.'))
}

/// Descargas: Tauri elige ~/Descargas y un nombre que no pise otro archivo.
/// Igual lo revisamos nosotros (si algo se ve raro, se cancela) y avisamos
/// cuando termina.
pub fn al_descargar(webview: Webview, evento: DownloadEvent<'_>) -> bool {
    match evento {
        DownloadEvent::Requested { destination, .. } => webview
            .app_handle()
            .path()
            .download_dir()
            .is_ok_and(|carpeta| descarga_segura(destination, &carpeta)),
        DownloadEvent::Finished {
            path: Some(ruta),
            success: true,
            ..
        } => {
            let nombre = ruta
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            avisos::descarga_lista(webview.app_handle().clone(), nombre, ruta);
            true
        }
        _ => true,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn url(texto: &str) -> Url {
        texto.parse().unwrap()
    }

    #[test]
    fn whatsapp_y_lo_interno_se_quedan_adentro() {
        assert!(se_queda_adentro(&url("https://web.whatsapp.com/")));
        assert!(se_queda_adentro(&url("blob:https://web.whatsapp.com/1234")));
        assert!(se_queda_adentro(&url("about:blank")));
        assert!(se_queda_adentro(&url("about:srcdoc")));
        // Las piezas internas que antes se abrían solas en el navegador
        assert!(se_queda_adentro(&url(
            "https://webtp.whatsapp.net/pdf-viewer/?locale=es_LA"
        )));
        assert!(se_queda_adentro(&url(
            "https://flows.whatsapp.net/flows/cache_management/"
        )));
    }

    #[test]
    fn lo_demas_sale_afuera() {
        assert!(!se_queda_adentro(&url("https://www.youtube.com/watch?v=x")));
        assert!(!se_queda_adentro(&url("https://faq.whatsapp.com/")));
        // Un sitio que se hace pasar por WhatsApp
        assert!(!se_queda_adentro(&url("https://web.whatsapp.com.malo.cl/")));
        assert!(!se_queda_adentro(&url(
            "https://flows.whatsapp.net.malo.cl/"
        )));
        assert!(!se_queda_adentro(&url("https://malowhatsapp.net/")));
        // Páginas armadas con código, o blobs creados por otro sitio
        assert!(!se_queda_adentro(&url("data:text/html,<h1>hola</h1>")));
        assert!(!se_queda_adentro(&url("blob:https://malo.cl/1234")));
        assert!(!se_queda_adentro(&url("blob:http://web.whatsapp.com/1234")));
        assert!(!se_queda_adentro(&url("about:config")));
        // WhatsApp, pero sin cifrar
        assert!(!se_queda_adentro(&url("http://web.whatsapp.com/")));
    }

    #[test]
    fn solo_se_abren_afuera_web_y_correo() {
        assert!(se_puede_abrir_afuera(&url("https://teto.example/")));
        assert!(se_puede_abrir_afuera(&url("mailto:hola@example.com")));
        assert!(!se_puede_abrir_afuera(&url("file:///etc/passwd")));
        assert!(!se_puede_abrir_afuera(&url("javascript:alert(1)")));
        assert!(!se_puede_abrir_afuera(&url("steam://run/123")));
    }

    #[test]
    fn descargas_solo_directo_en_la_carpeta() {
        let carpeta = Path::new("/home/teto/Descargas");
        assert!(descarga_segura(&carpeta.join("planilla.xlsx"), carpeta));
        assert!(descarga_segura(&carpeta.join("foto (1).jpg"), carpeta));
        // Subcarpetas, salirse con ../, otras carpetas, ocultos
        assert!(!descarga_segura(&carpeta.join("sub/archivo.txt"), carpeta));
        assert!(!descarga_segura(&carpeta.join("../.bashrc"), carpeta));
        assert!(!descarga_segura(
            Path::new("/home/teto/.config/autostart/x.desktop"),
            carpeta
        ));
        assert!(!descarga_segura(&carpeta.join(".escondido"), carpeta));
    }
}
