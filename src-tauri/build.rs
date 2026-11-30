fn main() {
    // Registramos nuestros comandos para poder darles permiso uno por uno
    // en capabilities/whatsapp.json.
    let comandos = tauri_build::AppManifest::new().commands(&["notificar", "no_leidos"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(comandos))
        .expect("falló tauri-build");
}
