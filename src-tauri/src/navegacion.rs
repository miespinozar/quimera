//! Navegación: qué se abre dentro de Quimera y qué se manda afuera.
//!
//! - Los links de los chats se abren en tu navegador, no dentro de Quimera.
//! - Los archivos que descargas de WhatsApp van a ~/Descargas.

use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{AppHandle, Manager, Url, Webview, Wry};
use tauri_plugin_opener::OpenerExt;

use crate::avisos;

/// El sitio que se carga dentro de Quimera.
const SITIO: &str = "web.whatsapp.com";

/// Dominio de las piezas internas de WhatsApp (el visor de PDF, la caché…).
/// Se cargan como mini páginas (iframes) dentro de WhatsApp.
const PIEZAS_INTERNAS: &str = ".whatsapp.net";

/// ¿Esta dirección se puede cargar dentro de Quimera?
///
/// Además de WhatsApp y sus piezas internas, dejamos pasar `blob:`, `data:`
/// y `about:`, que son cosas de la página misma (imágenes, archivos,
/// páginas vacías).
pub fn se_queda_adentro(url: &Url) -> bool {
    match url.scheme() {
        "https" => url
            .host_str()
            .is_some_and(|host| host == SITIO || host.ends_with(PIEZAS_INTERNAS)),
        "blob" | "data" | "about" => true,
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

/// Descargas: Tauri ya elige ~/Descargas y un nombre que no pise otro
/// archivo; nosotros solo avisamos cuando termina.
pub fn al_descargar(webview: Webview, evento: DownloadEvent<'_>) -> bool {
    if let DownloadEvent::Finished {
        path: Some(ruta),
        success: true,
        ..
    } = evento
    {
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        avisos::descarga_lista(webview.app_handle().clone(), nombre, ruta);
    }
    true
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
}
