//! Ajustes e historial en archivos JSON (RF-07, RF-09).
//!
//! Los DTOs viven aquí y convierten desde y hacia los modelos de `dicta-core`, que
//! no llevan serde. Cada archivo lleva un campo `version`. Un archivo dañado se
//! renombra a `{archivo}.danado` y se sigue con los valores por defecto (ADR 0015).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dicta_core::error::CoreError;
use dicta_core::model::{DictationMode, HistoryEntry, Hotkey, ModelChoice, Replacement, Settings};
use dicta_core::ports::{HistoryRepository, SettingsRepository};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Entradas que conserva el historial (RF-09).
pub const HISTORY_LIMIT: usize = 20;

/// Versión del formato de `settings.json` y `history.json`.
pub const FORMAT_VERSION: u32 = 1;

const SETTINGS_FILE: &str = "settings.json";
const HISTORY_FILE: &str = "history.json";
const DAMAGED_SUFFIX: &str = ".danado";

// ---------------------------------------------------------------------------
// Ajustes
// ---------------------------------------------------------------------------

/// Ajustes en `{data_dir}/settings.json`.
pub struct JsonSettingsRepository {
    path: PathBuf,
}

impl JsonSettingsRepository {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(SETTINGS_FILE),
        }
    }
}

impl SettingsRepository for JsonSettingsRepository {
    fn load(&self) -> Result<Settings, CoreError> {
        Ok(
            load_or_default(&self.path, |dto: SettingsDto| dto.into_settings())?
                .unwrap_or_default(),
        )
    }

    fn save(&self, settings: &Settings) -> Result<(), CoreError> {
        write_atomic(&self.path, &SettingsDto::from_settings(settings))
    }
}

#[derive(Serialize, Deserialize)]
struct SettingsDto {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hotkey: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    // `null` y un campo que falta significan lo mismo: el micrófono predeterminado.
    #[serde(default)]
    microphone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dictionary: Option<Vec<ReplacementDto>>,
}

#[derive(Serialize, Deserialize)]
struct ReplacementDto {
    from: String,
    to: String,
}

impl SettingsDto {
    fn from_settings(settings: &Settings) -> Self {
        Self {
            version: FORMAT_VERSION,
            hotkey: Some(settings.hotkey.0.clone()),
            mode: Some(
                match settings.mode {
                    DictationMode::Hold => "hold",
                    DictationMode::Toggle => "toggle",
                }
                .to_owned(),
            ),
            microphone: settings.microphone.clone(),
            model: Some(
                match settings.model {
                    ModelChoice::Fast => "fast",
                    ModelChoice::Accurate => "accurate",
                }
                .to_owned(),
            ),
            dictionary: Some(
                settings
                    .dictionary
                    .iter()
                    .map(|r| ReplacementDto {
                        from: r.from.clone(),
                        to: r.to.clone(),
                    })
                    .collect(),
            ),
        }
    }

    /// Convierte a `Settings`. Los campos que faltan toman su valor por defecto.
    /// Devuelve `None` si un valor no es válido.
    fn into_settings(self) -> Option<Settings> {
        if self.version != FORMAT_VERSION {
            return None;
        }
        let defaults = Settings::default();
        let mode = match self.mode.as_deref() {
            None => defaults.mode,
            Some("hold") => DictationMode::Hold,
            Some("toggle") => DictationMode::Toggle,
            Some(_) => return None,
        };
        let model = match self.model.as_deref() {
            None => defaults.model,
            Some("fast") => ModelChoice::Fast,
            Some("accurate") => ModelChoice::Accurate,
            Some(_) => return None,
        };
        let hotkey = match self.hotkey {
            None => defaults.hotkey,
            Some(h) if h.trim().is_empty() => return None,
            Some(h) => Hotkey(h),
        };
        let dictionary = match self.dictionary {
            None => defaults.dictionary,
            Some(list) => list
                .into_iter()
                .map(|r| Replacement {
                    from: r.from,
                    to: r.to,
                })
                .collect(),
        };
        Some(Settings {
            hotkey,
            mode,
            microphone: self.microphone,
            model,
            dictionary,
        })
    }
}

// ---------------------------------------------------------------------------
// Historial
// ---------------------------------------------------------------------------

/// Historial en `{data_dir}/history.json`, con la entrada más reciente primero.
pub struct JsonHistoryRepository {
    path: PathBuf,
}

impl JsonHistoryRepository {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(HISTORY_FILE),
        }
    }

    fn entries(&self) -> Result<Vec<HistoryEntry>, CoreError> {
        Ok(load_or_default(&self.path, HistoryDto::into_entries)?.unwrap_or_default())
    }
}

impl HistoryRepository for JsonHistoryRepository {
    fn append(&self, entry: HistoryEntry) -> Result<(), CoreError> {
        let mut entries = self.entries()?;
        entries.insert(0, entry);
        entries.truncate(HISTORY_LIMIT);
        write_atomic(&self.path, &HistoryDto::from_entries(&entries))
    }

    fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError> {
        let mut entries = self.entries()?;
        entries.truncate(limit);
        Ok(entries)
    }
}

#[derive(Serialize, Deserialize)]
struct HistoryDto {
    version: u32,
    entries: Vec<HistoryEntryDto>,
}

/// Solo el texto y la fecha: nunca el audio (RNF-03).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryEntryDto {
    text: String,
    /// Milisegundos desde el 1 de enero de 1970 (UTC).
    created_at: u64,
}

impl HistoryDto {
    fn from_entries(entries: &[HistoryEntry]) -> Self {
        Self {
            version: FORMAT_VERSION,
            entries: entries
                .iter()
                .map(|e| HistoryEntryDto {
                    text: e.text.clone(),
                    created_at: to_millis(e.created_at),
                })
                .collect(),
        }
    }

    fn into_entries(self) -> Option<Vec<HistoryEntry>> {
        if self.version != FORMAT_VERSION {
            return None;
        }
        Some(
            self.entries
                .into_iter()
                .map(|e| HistoryEntry {
                    text: e.text,
                    created_at: UNIX_EPOCH + Duration::from_millis(e.created_at),
                })
                .collect(),
        )
    }
}

/// Milisegundos desde 1970. Una fecha anterior cuenta como 0.
fn to_millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Archivos
// ---------------------------------------------------------------------------

/// Lee y convierte el archivo. Devuelve `None` si no existe o si estaba dañado; en
/// ese caso lo renombra a `{archivo}.danado`, sobrescribiendo uno anterior.
fn load_or_default<D, T>(
    path: &Path,
    convert: impl FnOnce(D) -> Option<T>,
) -> Result<Option<T>, CoreError>
where
    D: DeserializeOwned,
{
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            // No es UTF-8 válido: cuenta como dañado.
            set_aside(path)?;
            return Ok(None);
        }
        Err(e) => return Err(storage_error(path, &e)),
    };
    match serde_json::from_str::<D>(&text).ok().and_then(convert) {
        Some(value) => Ok(Some(value)),
        None => {
            set_aside(path)?;
            Ok(None)
        }
    }
}

/// Renombra un archivo dañado a `{archivo}.danado` para revisarlo después.
fn set_aside(path: &Path) -> Result<(), CoreError> {
    let damaged = with_suffix(path, DAMAGED_SUFFIX);
    fs::rename(path, &damaged).map_err(|e| storage_error(path, &e))
}

/// Escribe primero `{archivo}.tmp` y lo renombra sobre el archivo, para no dejarlo a
/// medias. Crea la carpeta si no existe.
fn write_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), CoreError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| storage_error(dir, &e))?;
    }
    let json = serde_json::to_string_pretty(value)
        .map_err(|e| CoreError::Storage(format!("no se pudo preparar {}: {e}", path.display())))?;
    let tmp = with_suffix(path, ".tmp");
    fs::write(&tmp, json).map_err(|e| storage_error(&tmp, &e))?;
    fs::rename(&tmp, path).map_err(|e| storage_error(path, &e))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn storage_error(path: &Path, error: &std::io::Error) -> CoreError {
    CoreError::Storage(format!("no se pudo usar {}: {error}", path.display()))
}
