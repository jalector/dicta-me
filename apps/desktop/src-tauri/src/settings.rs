//! Comandos de los ajustes (RF-07, RF-10, RF-11). Ver ADR 0022, ADR 0023 y ADR 0024.
//!
//! Hay un comando por ajuste: cada uno lee los ajustes del disco, cambia un solo
//! campo, los guarda y reinicia la sesión. Dos cambios seguidos no se pisan.

use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use dicta_adapters::audio;
use dicta_adapters::models::{missing_files, models_dir, voice_model};
use dicta_adapters::storage::JsonSettingsRepository;
use dicta_core::model::{DictationMode, Hotkey, ModelChoice, Replacement, Settings};
use dicta_core::ports::SettingsRepository;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::discard_if_damaged;
use crate::events::emit_logged;
use crate::hotkey;
use crate::restart;
use crate::state::{AppState, AppStatus, StartFailure};

/// Se guardó y se aplicó un ajuste. No lleva datos: cada ventana vuelve a leerlos.
pub const SETTINGS_CHANGED: &str = "settings:changed";

/// Por qué no se pudo aplicar un cambio. Los textos en español los pone la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsError {
    /// El atajo no se entiende o impediría escribir con normalidad.
    HotkeyInvalid,
    /// Otra app ya usa el atajo.
    HotkeyTaken,
    /// El modelo falta, está incompleto o está dañado. El actual sigue funcionando.
    ModelMissing,
    /// No se pudieron leer o guardar los ajustes. La sesión no cambió.
    Storage,
    /// El cambio se guardó, pero el dictado no volvió a arrancar.
    StartFailed,
}

/// Ajustes que muestra la ventana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub hotkey: String,
    pub mode: ModePayload,
    /// `None`: micrófono predeterminado del sistema.
    pub microphone: Option<String>,
    pub model: ModelPayload,
    pub dictionary: Vec<ReplacementPayload>,
}

/// `DictationMode` con los nombres de `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModePayload {
    Hold,
    Toggle,
}

/// `ModelChoice` con los nombres de `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelPayload {
    Fast,
    Accurate,
}

/// Reemplazo del diccionario personal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementPayload {
    pub from: String,
    pub to: String,
}

impl From<Settings> for SettingsPayload {
    fn from(settings: Settings) -> Self {
        Self {
            hotkey: settings.hotkey.0,
            mode: settings.mode.into(),
            microphone: settings.microphone,
            model: settings.model.into(),
            dictionary: settings
                .dictionary
                .into_iter()
                .map(|Replacement { from, to }| ReplacementPayload { from, to })
                .collect(),
        }
    }
}

impl From<ReplacementPayload> for Replacement {
    fn from(ReplacementPayload { from, to }: ReplacementPayload) -> Self {
        Self { from, to }
    }
}

impl From<DictationMode> for ModePayload {
    fn from(mode: DictationMode) -> Self {
        match mode {
            DictationMode::Hold => Self::Hold,
            DictationMode::Toggle => Self::Toggle,
        }
    }
}

impl From<ModePayload> for DictationMode {
    fn from(mode: ModePayload) -> Self {
        match mode {
            ModePayload::Hold => Self::Hold,
            ModePayload::Toggle => Self::Toggle,
        }
    }
}

impl From<ModelChoice> for ModelPayload {
    fn from(model: ModelChoice) -> Self {
        match model {
            ModelChoice::Fast => Self::Fast,
            ModelChoice::Accurate => Self::Accurate,
        }
    }
}

impl From<ModelPayload> for ModelChoice {
    fn from(model: ModelPayload) -> Self {
        match model {
            ModelPayload::Fast => Self::Fast,
            ModelPayload::Accurate => Self::Accurate,
        }
    }
}

/// Ajustes guardados.
#[tauri::command(async)]
pub fn get_settings(app: AppHandle) -> Result<SettingsPayload, SettingsError> {
    let settings = repository(&app)?.load().map_err(|e| storage(&e))?;
    Ok(settings.into())
}

/// Cambia el atajo. Comprueba que se pueda usar antes de guardar: si no, el anterior
/// sigue funcionando y no hay nada que deshacer.
#[tauri::command]
pub async fn set_hotkey(app: AppHandle, hotkey: String) -> Result<SettingsPayload, SettingsError> {
    update(app, move |app, settings| {
        let chosen = Hotkey(hotkey);
        let shortcut = hotkey::validate_choice(&chosen)?;
        // Un atajo que ya es nuestro no está ocupado, aunque el sistema diga que sí.
        let ours = hotkey::is_registered(app, shortcut);
        let same = hotkey::to_plugin_shortcut(&settings.hotkey).is_ok_and(|s| s == shortcut);
        if ours && same {
            return Ok(false);
        }
        if !ours && !hotkey::is_available(app, shortcut) {
            return Err(SettingsError::HotkeyTaken);
        }
        settings.hotkey = chosen;
        Ok(true)
    })
    .await
}

/// Cambia entre mantener y alternar (RF-10).
#[tauri::command]
pub async fn set_mode(app: AppHandle, mode: ModePayload) -> Result<SettingsPayload, SettingsError> {
    update(app, move |_, settings| {
        Ok(replace(&mut settings.mode, mode.into()))
    })
    .await
}

/// Cambia el micrófono. `None` es el predeterminado del sistema. No comprueba que esté
/// conectado: mientras falte, se dicta con el predeterminado.
#[tauri::command]
pub async fn set_microphone(
    app: AppHandle,
    microphone: Option<String>,
) -> Result<SettingsPayload, SettingsError> {
    update(app, move |_, settings| {
        Ok(replace(&mut settings.microphone, microphone))
    })
    .await
}

/// Cambia a un modelo ya descargado (RF-07). Lo comprueba antes de guardar: si falta o
/// está dañado, el actual sigue funcionando y no hay nada que deshacer.
#[tauri::command]
pub async fn set_model(
    app: AppHandle,
    model: ModelPayload,
) -> Result<SettingsPayload, SettingsError> {
    blocking(move || apply_model(&app, model.into())).await
}

/// Cambia de modelo desde un hilo aparte: el de `set_model` o el de la descarga.
pub fn apply_model(app: &AppHandle, choice: ModelChoice) -> Result<SettingsPayload, SettingsError> {
    apply(app, |app, settings| {
        // Sin modelo hay que reiniciar aunque el de los ajustes no cambie: el archivo
        // pudo aparecer después de arrancar.
        let without_model =
            app.state::<AppState>().status() == AppStatus::Unavailable(StartFailure::ModelMissing);
        if settings.model == choice && !without_model {
            return Ok(false);
        }
        check_model(&models_dir(&data_dir(app)?), choice)?;
        settings.model = choice;
        Ok(true)
    })
}

/// Comprueba que el modelo esté completo y que su SHA-256 coincida. Si no coincide,
/// borra el archivo.
fn check_model(models: &Path, choice: ModelChoice) -> Result<(), SettingsError> {
    if !missing_files(models, choice).is_empty()
        || discard_if_damaged(models, voice_model(choice)).map_err(|e| storage(&e))?
    {
        return Err(SettingsError::ModelMissing);
    }
    Ok(())
}

/// Cambia el diccionario completo (RF-11). La ventana ya quitó los espacios de los
/// extremos y rechazó las frases vacías y las repetidas.
#[tauri::command]
pub async fn set_dictionary(
    app: AppHandle,
    dictionary: Vec<ReplacementPayload>,
) -> Result<SettingsPayload, SettingsError> {
    let dictionary = dictionary.into_iter().map(Replacement::from).collect();
    update(app, move |_, settings| {
        Ok(replace(&mut settings.dictionary, dictionary))
    })
    .await
}

/// Nombres de los micrófonos conectados, sin repetir. No abre ninguno.
///
/// El detalle de un error solo sale en stderr.
#[tauri::command(async)]
pub fn list_microphones() -> Result<Vec<String>, ()> {
    audio::input_device_names().map_err(|e| eprintln!("dicta-me: {e}"))
}

/// `apply` para los comandos, en un hilo aparte.
async fn update(
    app: AppHandle,
    change: impl FnOnce(&AppHandle, &mut Settings) -> Result<bool, SettingsError> + Send + 'static,
) -> Result<SettingsPayload, SettingsError> {
    blocking(move || apply(&app, change)).await
}

/// Corre `work` en un hilo aparte, porque puede esperar a que termine un dictado.
async fn blocking(
    work: impl FnOnce() -> Result<SettingsPayload, SettingsError> + Send + 'static,
) -> Result<SettingsPayload, SettingsError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        // Solo falla si el hilo entró en pánico, y no se sabe en qué punto.
        .unwrap_or(Err(SettingsError::StartFailed))
}

/// Aplica un cambio en el orden del ADR 0022. `change` modifica los ajustes leídos del
/// disco y devuelve `false` si no hay nada que aplicar.
///
/// Nunca corre en el hilo principal. El candado hace que los cambios se apliquen de
/// uno en uno.
fn apply(
    app: &AppHandle,
    change: impl FnOnce(&AppHandle, &mut Settings) -> Result<bool, SettingsError>,
) -> Result<SettingsPayload, SettingsError> {
    let state = app.state::<AppState>();
    let mut runtime = state
        .runtime()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let repository = repository(app)?;
    let mut settings = repository.load().map_err(|e| storage(&e))?;
    if !change(app, &mut settings)? {
        return Ok(settings.into());
    }
    repository.save(&settings).map_err(|e| storage(&e))?;

    let failure = restart::restart(app, &mut runtime);
    // También si el dictado no volvió a arrancar: el cambio ya está en el disco.
    emit_logged(app, SETTINGS_CHANGED, ());
    match failure {
        Some(_) => Err(SettingsError::StartFailed),
        None => Ok(settings.into()),
    }
}

/// Pone `value` en `field` e indica si era distinto.
fn replace<T: PartialEq>(field: &mut T, value: T) -> bool {
    let changed = *field != value;
    *field = value;
    changed
}

fn repository(app: &AppHandle) -> Result<JsonSettingsRepository, SettingsError> {
    Ok(JsonSettingsRepository::new(&data_dir(app)?))
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, SettingsError> {
    app.path().app_data_dir().map_err(|e| storage(&e))
}

/// El detalle del error solo sale en stderr.
fn storage(error: &dyn std::fmt::Display) -> SettingsError {
    eprintln!("dicta-me: {error}");
    SettingsError::Storage
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use dicta_adapters::models::{ModelFile, VAD_MODEL};

    use super::*;

    fn json<T: Serialize>(value: &T) -> String {
        serde_json::to_string(value).expect("valor serializable")
    }

    #[test]
    fn rf07_maps_settings_to_payload() {
        assert_eq!(
            json(&SettingsPayload::from(Settings::default())),
            r#"{"hotkey":"Ctrl+Alt+Space","mode":"hold","microphone":null,"model":"fast","dictionary":[]}"#
        );

        let custom = Settings {
            hotkey: Hotkey("F9".into()),
            mode: DictationMode::Toggle,
            microphone: Some("Diadema".into()),
            model: ModelChoice::Accurate,
            dictionary: vec![Replacement {
                from: "punto y aparte".into(),
                to: "\n".into(),
            }],
        };
        assert_eq!(
            json(&SettingsPayload::from(custom)),
            r#"{"hotkey":"F9","mode":"toggle","microphone":"Diadema","model":"accurate","dictionary":[{"from":"punto y aparte","to":"\n"}]}"#
        );
    }

    #[test]
    fn rf07_maps_settings_errors_to_names() {
        let rows = [
            (SettingsError::HotkeyInvalid, r#""hotkeyInvalid""#),
            (SettingsError::HotkeyTaken, r#""hotkeyTaken""#),
            (SettingsError::ModelMissing, r#""modelMissing""#),
            (SettingsError::Storage, r#""storage""#),
            (SettingsError::StartFailed, r#""startFailed""#),
        ];

        for (error, expected) in rows {
            assert_eq!(json(&error), expected);
        }
    }

    #[test]
    fn rf11_reads_replacements_from_the_window() {
        let read: ReplacementPayload =
            serde_json::from_str(r#"{"from":"punto y aparte","to":"\n"}"#).expect("reemplazo");

        assert_eq!(
            Replacement::from(read),
            Replacement {
                from: "punto y aparte".into(),
                to: "\n".into(),
            }
        );
    }

    #[test]
    fn rf07_reads_model_names_from_the_window() {
        for choice in [ModelChoice::Fast, ModelChoice::Accurate] {
            let name = json(&ModelPayload::from(choice));
            let read: ModelPayload = serde_json::from_str(&name).expect("modelo válido");
            assert_eq!(ModelChoice::from(read), choice);
        }
        assert!(serde_json::from_str::<ModelPayload>(r#""otro""#).is_err());
    }

    #[test]
    fn rf07_rejects_a_missing_or_damaged_model() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let voice = voice_model(ModelChoice::Fast);
        let create = |file: &ModelFile| {
            File::create(dir.path().join(file.name))
                .and_then(|created| created.set_len(file.size))
                .expect("archivo de prueba");
        };

        // Falta el VAD, y sin él tampoco se puede dictar.
        create(voice);
        assert_eq!(
            check_model(dir.path(), ModelChoice::Fast),
            Err(SettingsError::ModelMissing)
        );
        assert!(dir.path().join(voice.name).exists());

        // Los tamaños coinciden, pero el modelo está lleno de ceros.
        create(&VAD_MODEL);
        assert_eq!(
            check_model(dir.path(), ModelChoice::Fast),
            Err(SettingsError::ModelMissing)
        );
        assert!(!dir.path().join(voice.name).exists());
    }

    #[test]
    fn rf10_reads_mode_names_from_the_window() {
        for mode in [DictationMode::Hold, DictationMode::Toggle] {
            let name = json(&ModePayload::from(mode));
            let read: ModePayload = serde_json::from_str(&name).expect("modo válido");
            assert_eq!(DictationMode::from(read), mode);
        }
        assert!(serde_json::from_str::<ModePayload>(r#""otro""#).is_err());
    }
}
