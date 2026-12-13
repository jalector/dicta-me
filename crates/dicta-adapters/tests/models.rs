//! Pruebas de los nombres de modelo y la carpeta de datos (RF-03, RF-07).

use std::path::Path;

use dicta_adapters::models::{APP_IDENTIFIER, model_file, models_dir};
use dicta_core::model::ModelChoice;

#[test]
fn rf07_model_files_match_model_choice() {
    assert_eq!(model_file(ModelChoice::Fast), "ggml-base-q5_1.bin");
    assert_eq!(model_file(ModelChoice::Accurate), "ggml-small-q5_1.bin");
    assert_eq!(
        models_dir(Path::new("datos")),
        Path::new("datos").join("models")
    );
}

#[test]
fn rf03_app_identifier_matches_tauri_config() {
    let config =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/tauri.conf.json");
    let text = std::fs::read_to_string(config).expect("tauri.conf.json");

    let expected = format!("\"identifier\": \"{APP_IDENTIFIER}\"");
    assert!(
        text.contains(&expected),
        "tauri.conf.json no contiene {expected}"
    );
}
