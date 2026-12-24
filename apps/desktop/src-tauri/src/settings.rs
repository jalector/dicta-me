//! Comandos de la ventana de ajustes (RF-07, RF-10, RF-11). Ver ADR 0022 y ADR 0023.
//!
//! Hay un comando por ajuste: cada uno lee los ajustes del disco, cambia un solo
//! campo, los guarda y reinicia la sesión. Dos cambios seguidos no se pisan.

use std::sync::PoisonError;

use dicta_adapters::audio;
use dicta_adapters::storage::JsonSettingsRepository;
use dicta_core::model::{DictationMode, Hotkey, Replacement, Settings};
use dicta_core::ports::SettingsRepository;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::hotkey;
use crate::restart;
use crate::state::AppState;

/// Por qué no se pudo aplicar un cambio. Los textos en español los pone la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsError {
    /// El atajo no se entiende o impediría escribir con normalidad.
    HotkeyInvalid,
    /// Otra app ya usa el atajo.
    HotkeyTaken,
    /// No se pudieron leer o guardar los ajustes. La sesión no cambió.
    Storage,
    /// El cambio se guardó, pero el dictado no volvió a arrancar.
    StartFailed,
}

/// Ajustes que muestra la ventana. El modelo llega con SPEC 06.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub hotkey: String,
    pub mode: ModePayload,
    /// `None`: micrófono predeterminado del sistema.
    pub microphone: Option<String>,
    pub dictionary: Vec<ReplacementPayload>,
}

/// `DictationMode` con los nombres de `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModePayload {
    Hold,
    Toggle,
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

/// Aplica un cambio en el orden del ADR 0022. `change` modifica los ajustes leídos del
/// disco y devuelve `false` si no hay nada que aplicar.
///
/// Corre en un hilo aparte, porque puede esperar a que termine un dictado. El candado
/// hace que los cambios se apliquen de uno en uno.
async fn update(
    app: AppHandle,
    change: impl FnOnce(&AppHandle, &mut Settings) -> Result<bool, SettingsError> + Send + 'static,
) -> Result<SettingsPayload, SettingsError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut runtime = state
            .runtime()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        let repository = repository(&app)?;
        let mut settings = repository.load().map_err(|e| storage(&e))?;
        if !change(&app, &mut settings)? {
            return Ok(settings.into());
        }
        repository.save(&settings).map_err(|e| storage(&e))?;

        match restart::restart(&app, &mut runtime) {
            Some(_) => Err(SettingsError::StartFailed),
            None => Ok(settings.into()),
        }
    })
    .await
    // Solo falla si el hilo entró en pánico, y no se sabe en qué punto.
    .unwrap_or(Err(SettingsError::StartFailed))
}

/// Pone `value` en `field` e indica si era distinto.
fn replace<T: PartialEq>(field: &mut T, value: T) -> bool {
    let changed = *field != value;
    *field = value;
    changed
}

fn repository(app: &AppHandle) -> Result<JsonSettingsRepository, SettingsError> {
    let data_dir = app.path().app_data_dir().map_err(|e| storage(&e))?;
    Ok(JsonSettingsRepository::new(&data_dir))
}

/// El detalle del error solo sale en stderr.
fn storage(error: &dyn std::fmt::Display) -> SettingsError {
    eprintln!("dicta-me: {error}");
    SettingsError::Storage
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(value: &T) -> String {
        serde_json::to_string(value).expect("valor serializable")
    }

    #[test]
    fn rf07_maps_settings_to_payload() {
        assert_eq!(
            json(&SettingsPayload::from(Settings::default())),
            r#"{"hotkey":"Ctrl+Alt+Space","mode":"hold","microphone":null,"dictionary":[]}"#
        );

        let custom = Settings {
            hotkey: Hotkey("F9".into()),
            mode: DictationMode::Toggle,
            microphone: Some("Diadema".into()),
            dictionary: vec![Replacement {
                from: "punto y aparte".into(),
                to: "\n".into(),
            }],
            ..Settings::default()
        };
        assert_eq!(
            json(&SettingsPayload::from(custom)),
            r#"{"hotkey":"F9","mode":"toggle","microphone":"Diadema","dictionary":[{"from":"punto y aparte","to":"\n"}]}"#
        );
    }

    #[test]
    fn rf07_maps_settings_errors_to_names() {
        let rows = [
            (SettingsError::HotkeyInvalid, r#""hotkeyInvalid""#),
            (SettingsError::HotkeyTaken, r#""hotkeyTaken""#),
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
    fn rf10_reads_mode_names_from_the_window() {
        for mode in [DictationMode::Hold, DictationMode::Toggle] {
            let name = json(&ModePayload::from(mode));
            let read: ModePayload = serde_json::from_str(&name).expect("modo válido");
            assert_eq!(DictationMode::from(read), mode);
        }
        assert!(serde_json::from_str::<ModePayload>(r#""otro""#).is_err());
    }
}
