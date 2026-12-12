//! Nombres de los archivos de modelo y carpeta de datos de la app.
//!
//! En M3 la persona baja los modelos a mano a `{data_dir}/models/` con los comandos
//! del README. M4 los descarga desde la app con verificación SHA-256 (RF-08).

use std::path::{Path, PathBuf};

use dicta_core::model::ModelChoice;

/// Identificador de la app. Debe coincidir con `identifier` de `tauri.conf.json`:
/// la CLI no corre dentro de Tauri y necesita la misma carpeta de datos.
pub const APP_IDENTIFIER: &str = "io.github.jalector.dictame";

/// Modelo del VAD Silero de whisper.cpp (ADR 0013).
pub const VAD_MODEL_FILE: &str = "ggml-silero-v6.2.0.bin";

/// Archivo del modelo de voz que corresponde a cada opción de los ajustes (RF-07).
pub fn model_file(choice: ModelChoice) -> &'static str {
    match choice {
        ModelChoice::Fast => "ggml-base-q5_1.bin",
        ModelChoice::Accurate => "ggml-small-q5_1.bin",
    }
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
