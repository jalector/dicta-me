//! Catálogo de los archivos de modelo y carpeta de datos de la app.
//!
//! Los archivos viven en `{data_dir}/models/`. `download` los baja con verificación
//! SHA-256 (RF-08); la CLI y los equipos sin internet usan los comandos del README.

use std::fs;
use std::path::{Path, PathBuf};

use dicta_core::model::ModelChoice;

/// Identificador de la app. Debe coincidir con `identifier` de `tauri.conf.json`:
/// la CLI no corre dentro de Tauri y necesita la misma carpeta de datos.
pub const APP_IDENTIFIER: &str = "io.github.jalector.dictame";

/// Un archivo de modelo: de dónde se baja y cómo se comprueba (ADR 0024).
///
/// Los valores son los de la tabla «Modelos» del README.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub name: &'static str,
    pub url: &'static str,
    /// Tamaño exacto en bytes.
    pub size: u64,
    /// SHA-256 en hexadecimal y minúsculas.
    pub sha256: &'static str,
}

/// Modelo del VAD Silero de whisper.cpp (ADR 0013).
pub const VAD_MODEL: ModelFile = ModelFile {
    name: "ggml-silero-v6.2.0.bin",
    url: "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin",
    size: 885_098,
    sha256: "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987",
};

const FAST_MODEL: ModelFile = ModelFile {
    name: "ggml-base-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin",
    size: 59_707_625,
    sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
};

const ACCURATE_MODEL: ModelFile = ModelFile {
    name: "ggml-small-q5_1.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
    size: 190_085_487,
    sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
};

/// Modelo de voz que corresponde a cada opción de los ajustes (RF-07).
pub fn voice_model(choice: ModelChoice) -> &'static ModelFile {
    match choice {
        ModelChoice::Fast => &FAST_MODEL,
        ModelChoice::Accurate => &ACCURATE_MODEL,
    }
}

/// Indica si el archivo existe y mide lo que debe. No calcula el SHA-256: para eso
/// está `download::verify`.
pub fn is_installed(models: &Path, file: &ModelFile) -> bool {
    fs::metadata(models.join(file.name)).is_ok_and(|m| m.is_file() && m.len() == file.size)
}

/// Archivos que faltan para dictar con el modelo elegido. Primero va el VAD, que
/// sirve para los dos modelos y mide menos de 1 MB.
pub fn missing_files(models: &Path, choice: ModelChoice) -> Vec<&'static ModelFile> {
    [&VAD_MODEL, voice_model(choice)]
        .into_iter()
        .filter(|file| !is_installed(models, file))
        .collect()
}

/// Carpeta de los modelos dentro de la carpeta de datos.
pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
}

/// Carpeta de datos de la app fuera de Tauri: `%APPDATA%\{APP_IDENTIFIER}` en
/// Windows y `~/Library/Application Support/{APP_IDENTIFIER}` en macOS.
///
/// Es la misma que da Tauri con `app_data_dir`. Devuelve `None` si falta la
/// variable de entorno que la define.
pub fn default_data_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        PathBuf::from(std::env::var_os("HOME")?)
            .join("Library")
            .join("Application Support")
    };
    Some(base.join(APP_IDENTIFIER))
}
