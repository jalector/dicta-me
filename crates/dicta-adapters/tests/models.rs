//! Pruebas del catálogo de modelos y la carpeta de datos (RF-03, RF-07, RF-08).

use std::fs::File;
use std::path::Path;

use dicta_adapters::models::{
    APP_IDENTIFIER, ModelFile, VAD_MODEL, is_installed, missing_files, models_dir, voice_model,
};
use dicta_core::model::ModelChoice;

#[test]
fn rf07_model_files_match_model_choice() {
    assert_eq!(voice_model(ModelChoice::Fast).name, "ggml-base-q5_1.bin");
    assert_eq!(
        voice_model(ModelChoice::Accurate).name,
        "ggml-small-q5_1.bin"
    );
    assert_eq!(
        models_dir(Path::new("datos")),
        Path::new("datos").join("models")
    );
}

#[test]
fn rf08_readme_lists_every_model_file() {
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
    let text = std::fs::read_to_string(readme).expect("README.md");

    for file in [
        &VAD_MODEL,
        voice_model(ModelChoice::Fast),
        voice_model(ModelChoice::Accurate),
    ] {
        let row = text
            .lines()
            .find(|line| line.starts_with(&format!("| `{}` |", file.name)))
            .unwrap_or_else(|| panic!("el README no lista {}", file.name));

        assert!(row.contains(&format!(" {} ", file.url)), "URL: {row}");
        assert!(row.contains(&format!("`{}`", file.sha256)), "hash: {row}");
        // La tabla separa los miles con espacios.
        let size = format!("|{}|", file.size);
        assert!(row.replace(' ', "").contains(&size), "tamaño: {row}");
    }
}

/// Crea un archivo de `size` bytes sin escribir su contenido.
fn create_with_size(models: &Path, file: &ModelFile, size: u64) {
    File::create(models.join(file.name))
        .and_then(|created| created.set_len(size))
        .expect("archivo de prueba");
}

#[test]
fn rf08_wrong_size_counts_as_missing() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let fast = voice_model(ModelChoice::Fast);

    // Sin archivos faltan los dos, y el VAD va primero.
    assert_eq!(
        missing_files(dir.path(), ModelChoice::Fast),
        [&VAD_MODEL, fast]
    );

    create_with_size(dir.path(), &VAD_MODEL, VAD_MODEL.size);
    create_with_size(dir.path(), fast, fast.size / 2);
    assert!(is_installed(dir.path(), &VAD_MODEL));
    assert!(!is_installed(dir.path(), fast));
    assert_eq!(missing_files(dir.path(), ModelChoice::Fast), [fast]);

    create_with_size(dir.path(), fast, fast.size);
    assert!(missing_files(dir.path(), ModelChoice::Fast).is_empty());
    // El modelo preciso es otro archivo, y sigue faltando.
    assert_eq!(
        missing_files(dir.path(), ModelChoice::Accurate),
        [voice_model(ModelChoice::Accurate)]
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
