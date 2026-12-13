//! Pruebas de los ajustes e historial en JSON (RF-07, RF-09, RNF-03).

use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use dicta_adapters::storage::{HISTORY_LIMIT, JsonHistoryRepository, JsonSettingsRepository};
use dicta_core::model::{DictationMode, HistoryEntry, Hotkey, ModelChoice, Replacement, Settings};
use dicta_core::ports::{HistoryRepository, SettingsRepository};
use tempfile::TempDir;

fn entry(text: &str, millis: u64) -> HistoryEntry {
    HistoryEntry {
        text: text.to_owned(),
        created_at: UNIX_EPOCH + Duration::from_millis(millis),
    }
}

#[test]
fn rf07_loads_defaults_when_file_is_missing() {
    let dir = TempDir::new().unwrap();

    let settings = JsonSettingsRepository::new(dir.path()).load().unwrap();

    assert_eq!(settings, Settings::default());
}

#[test]
fn rf07_saves_and_loads_settings() {
    let dir = TempDir::new().unwrap();
    // Carpeta que todavía no existe: `save` la crea.
    let data_dir = dir.path().join("datos");
    let settings = Settings {
        hotkey: Hotkey("Ctrl+Shift+D".into()),
        mode: DictationMode::Toggle,
        microphone: Some("Micrófono USB".into()),
        model: ModelChoice::Accurate,
        dictionary: vec![Replacement {
            from: "punto y aparte".into(),
            to: "\n".into(),
        }],
    };

    JsonSettingsRepository::new(&data_dir)
        .save(&settings)
        .unwrap();
    let loaded = JsonSettingsRepository::new(&data_dir).load().unwrap();

    assert_eq!(loaded, settings);
    assert!(!data_dir.join("settings.json.tmp").exists());
}

#[test]
fn rf07_missing_fields_take_defaults() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("settings.json"),
        r#"{ "version": 1, "mode": "toggle", "desconocido": true }"#,
    )
    .unwrap();

    let settings = JsonSettingsRepository::new(dir.path()).load().unwrap();

    assert_eq!(
        settings,
        Settings {
            mode: DictationMode::Toggle,
            ..Settings::default()
        }
    );
}

#[test]
fn rf07_renames_damaged_settings_and_uses_defaults() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(dir.path().join("settings.json.danado"), "anterior").unwrap();
    fs::write(&path, "{ no es JSON").unwrap();

    let settings = JsonSettingsRepository::new(dir.path()).load().unwrap();

    assert_eq!(settings, Settings::default());
    assert!(!path.exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("settings.json.danado")).unwrap(),
        "{ no es JSON"
    );
}

#[test]
fn rf07_unknown_version_counts_as_damaged() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("settings.json"),
        r#"{ "version": 2, "mode": "toggle" }"#,
    )
    .unwrap();

    let settings = JsonSettingsRepository::new(dir.path()).load().unwrap();

    assert_eq!(settings, Settings::default());
    assert!(dir.path().join("settings.json.danado").exists());
}

#[test]
fn rf09_returns_empty_history_when_file_is_missing() {
    let dir = TempDir::new().unwrap();

    let entries = JsonHistoryRepository::new(dir.path()).recent(20).unwrap();

    assert!(entries.is_empty());
}

#[test]
fn rf09_recent_returns_newest_first() {
    let dir = TempDir::new().unwrap();
    let history = JsonHistoryRepository::new(dir.path());
    history.append(entry("primero", 1_000)).unwrap();
    history.append(entry("segundo", 2_000)).unwrap();
    history.append(entry("tercero", 3_000)).unwrap();

    let entries = history.recent(2).unwrap();

    assert_eq!(
        entries,
        vec![entry("tercero", 3_000), entry("segundo", 2_000)]
    );
}

#[test]
fn rf09_keeps_only_20_most_recent_entries() {
    let dir = TempDir::new().unwrap();
    let history = JsonHistoryRepository::new(dir.path());
    for i in 0..25 {
        history.append(entry(&format!("texto {i}"), i)).unwrap();
    }

    let entries = history.recent(100).unwrap();

    assert_eq!(entries.len(), HISTORY_LIMIT);
    assert_eq!(entries.first().unwrap().text, "texto 24");
    assert_eq!(entries.last().unwrap().text, "texto 5");
}

#[test]
fn rf09_history_survives_reopen() {
    let dir = TempDir::new().unwrap();
    JsonHistoryRepository::new(dir.path())
        .append(entry("Hola, mundo.", 1_797_379_200_000))
        .unwrap();

    let entries = JsonHistoryRepository::new(dir.path()).recent(20).unwrap();

    assert_eq!(entries, vec![entry("Hola, mundo.", 1_797_379_200_000)]);
}

#[test]
fn rf09_renames_damaged_history_and_starts_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("history.json"),
        r#"{ "version": 1, "entries": [{ "text": 5 }] }"#,
    )
    .unwrap();
    let history = JsonHistoryRepository::new(dir.path());

    assert!(history.recent(20).unwrap().is_empty());
    assert!(dir.path().join("history.json.danado").exists());

    history.append(entry("nuevo", 1)).unwrap();
    assert_eq!(history.recent(20).unwrap(), vec![entry("nuevo", 1)]);
}

#[test]
fn rnf03_history_entries_contain_only_text_and_date() {
    let dir = TempDir::new().unwrap();
    JsonHistoryRepository::new(dir.path())
        .append(entry("Hola, mundo.", 1_797_379_200_000))
        .unwrap();

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("history.json")).unwrap())
            .unwrap();

    assert_eq!(
        json,
        serde_json::json!({
            "version": 1,
            "entries": [{ "text": "Hola, mundo.", "createdAt": 1_797_379_200_000_u64 }]
        })
    );
}
