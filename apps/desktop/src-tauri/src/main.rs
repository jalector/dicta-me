// Evita que se abra una consola extra en Windows en las compilaciones de release. ¡No borrar!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Raíz de composición de dicta-me: crea los adaptadores, los inyecta en el núcleo
//! y registra los comandos y eventos de Tauri.

// El paso 9 de SPEC 03 conecta el atajo en la raíz de composición y quita este `allow`.
#[allow(dead_code)]
mod hotkey;

/// Devuelve la versión del núcleo; la ventana provisional la muestra.
#[tauri::command]
fn core_version() -> &'static str {
    dicta_core::VERSION
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![core_version])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la app de Tauri");
}
