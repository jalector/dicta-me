//! Atajo global con `tauri-plugin-global-shortcut` (RF-01).
//!
//! El adaptador traduce el atajo de los ajustes al formato del plugin y filtra la
//! autorrepetición del teclado: el contrato de `HotkeyListener` pide un solo
//! `Pressed` por pulsación física.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dicta_core::error::CoreError;
use dicta_core::model::{Hotkey, HotkeyEvent};
use dicta_core::ports::{HotkeyCallback, HotkeyListener};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::settings::SettingsError;

/// Adaptador de `HotkeyListener` con el plugin de atajos globales de Tauri.
///
/// El atajo queda registrado mientras exista el adaptador.
pub struct TauriHotkeyListener {
    app: AppHandle,
    registered: Option<Shortcut>,
}

impl TauriHotkeyListener {
    /// El plugin debe estar registrado en la app antes de llamar a `register`.
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            registered: None,
        }
    }
}

impl HotkeyListener for TauriHotkeyListener {
    fn register(&mut self, hotkey: Hotkey, on_event: HotkeyCallback) -> Result<(), CoreError> {
        let shortcut = to_plugin_shortcut(&hotkey)?;
        let filter = Arc::new(RepeatFilter::default());
        self.app
            .global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                let event = match event.state {
                    ShortcutState::Pressed => HotkeyEvent::Pressed,
                    ShortcutState::Released => HotkeyEvent::Released,
                };
                if filter.accept(event) {
                    on_event(event);
                }
            })
            .map_err(|e| {
                // `CoreError::Hotkey` ya antepone "No se pudo registrar el atajo".
                CoreError::Hotkey(format!(
                    "{}. Puede que otra app lo esté usando ({e})",
                    hotkey.0
                ))
            })?;
        self.registered = Some(shortcut);
        Ok(())
    }
}

impl Drop for TauriHotkeyListener {
    fn drop(&mut self) {
        if let Some(shortcut) = self.registered.take() {
            let _ = self.app.global_shortcut().unregister(shortcut);
        }
    }
}

/// Traduce un atajo como `"Ctrl+Alt+Space"` al formato del plugin.
///
/// Acepta los modificadores `Ctrl`, `Alt`, `Shift` y `Win`, sin distinguir
/// mayúsculas, y una tecla final con los nombres del plugin (`Space`, `A`, `F1`…).
pub fn to_plugin_shortcut(hotkey: &Hotkey) -> Result<Shortcut, CoreError> {
    let invalid = || CoreError::Hotkey(format!("no se entiende «{}»", hotkey.0));
    let mut tokens: Vec<&str> = hotkey.0.split('+').map(str::trim).collect();
    let key = tokens.pop().filter(|k| !k.is_empty()).ok_or_else(invalid)?;

    let mut mods = Modifiers::empty();
    for token in tokens {
        mods |= match token.to_ascii_lowercase().as_str() {
            "ctrl" => Modifiers::CONTROL,
            "alt" => Modifiers::ALT,
            "shift" => Modifiers::SHIFT,
            "win" => Modifiers::SUPER,
            _ => return Err(invalid()),
        };
    }

    // La tecla sola se interpreta con el analizador del plugin. Una tecla que también
    // es modificador, como "Ctrl+Alt", no cuenta como tecla final.
    let key: Code = key
        .parse::<Shortcut>()
        .ok()
        .filter(|parsed| parsed.mods.is_empty())
        .map(|parsed| parsed.key)
        .ok_or_else(invalid)?;
    Ok(Shortcut::new(Some(mods), key))
}

/// Valida un atajo elegido en la ventana de ajustes (RF-07).
///
/// Pide `Ctrl`, `Alt` o `Win` con otra tecla, o una tecla de función. Una letra sola,
/// o con `Shift`, no se podría volver a escribir en ninguna app. La regla no aplica al
/// atajo que ya está en `settings.json`.
pub fn validate_choice(hotkey: &Hotkey) -> Result<Shortcut, SettingsError> {
    let shortcut = to_plugin_shortcut(hotkey).map_err(|_| SettingsError::HotkeyInvalid)?;
    let has_modifier = shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER);
    if has_modifier || is_function_key(shortcut.key) {
        Ok(shortcut)
    } else {
        Err(SettingsError::HotkeyInvalid)
    }
}

/// Indica si esta app ya tiene registrado el atajo.
pub fn is_registered(app: &AppHandle, shortcut: Shortcut) -> bool {
    app.global_shortcut().is_registered(shortcut)
}

/// Indica si el atajo está libre: lo registra y lo suelta enseguida.
///
/// Pasa por el hilo principal y espera su respuesta, así que no se llama desde él.
pub fn is_available(app: &AppHandle, shortcut: Shortcut) -> bool {
    let shortcuts = app.global_shortcut();
    shortcuts.register(shortcut).is_ok() && shortcuts.unregister(shortcut).is_ok()
}

fn is_function_key(key: Code) -> bool {
    use Code::*;
    matches!(
        key,
        F1 | F2
            | F3
            | F4
            | F5
            | F6
            | F7
            | F8
            | F9
            | F10
            | F11
            | F12
            | F13
            | F14
            | F15
            | F16
            | F17
            | F18
            | F19
            | F20
            | F21
            | F22
            | F23
            | F24
    )
}

/// Filtro de autorrepetición: deja pasar un `Pressed` solo si el atajo estaba
/// suelto, y un `Released` solo si estaba presionado.
#[derive(Debug, Default)]
pub struct RepeatFilter {
    pressed: AtomicBool,
}

impl RepeatFilter {
    pub fn accept(&self, event: HotkeyEvent) -> bool {
        match event {
            HotkeyEvent::Pressed => !self.pressed.swap(true, Ordering::SeqCst),
            HotkeyEvent::Released => self.pressed.swap(false, Ordering::SeqCst),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hotkey(text: &str) -> Hotkey {
        Hotkey(text.to_owned())
    }

    #[test]
    fn rf01_translates_default_hotkey() {
        let shortcut = to_plugin_shortcut(&hotkey("Ctrl+Alt+Space")).expect("atajo válido");

        assert_eq!(
            shortcut,
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
        );
        assert_eq!(
            to_plugin_shortcut(&hotkey("Win+Shift+D")).expect("atajo válido"),
            Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyD)
        );
    }

    #[test]
    fn rf01_rejects_unknown_key() {
        for text in ["Ctrl+Alt+Foo", "Hyper+Space", "Ctrl+Alt", "Ctrl+", ""] {
            assert!(
                matches!(to_plugin_shortcut(&hotkey(text)), Err(CoreError::Hotkey(_))),
                "debía rechazar «{text}»"
            );
        }
    }

    #[test]
    fn rf07_accepts_hotkeys_with_modifier_or_function_key() {
        for text in [
            "Ctrl+Alt+Space",
            "Ctrl+D",
            "Alt+1",
            "Win+Shift+D",
            "F9",
            "F24",
            "Shift+F1",
        ] {
            let chosen = hotkey(text);
            assert_eq!(
                validate_choice(&chosen),
                Ok(to_plugin_shortcut(&chosen).expect("atajo válido")),
                "«{text}»"
            );
        }
    }

    #[test]
    fn rf07_rejects_hotkeys_that_would_block_typing() {
        for text in ["D", "Shift+D", "Space", "Enter", "Ctrl+Alt", "Ctrl+Ñ", ""] {
            assert_eq!(
                validate_choice(&hotkey(text)),
                Err(SettingsError::HotkeyInvalid),
                "«{text}»"
            );
        }
    }

    #[test]
    fn rf01_filters_key_autorepeat() {
        let filter = RepeatFilter::default();

        let accepted: Vec<bool> = [
            HotkeyEvent::Pressed,
            HotkeyEvent::Pressed,
            HotkeyEvent::Pressed,
            HotkeyEvent::Released,
            HotkeyEvent::Pressed,
        ]
        .into_iter()
        .map(|event| filter.accept(event))
        .collect();

        assert_eq!(accepted, vec![true, false, false, true, true]);
    }

    #[test]
    fn rf01_ignores_release_without_press() {
        let filter = RepeatFilter::default();

        assert!(!filter.accept(HotkeyEvent::Released));
        assert!(filter.accept(HotkeyEvent::Pressed));
        assert!(filter.accept(HotkeyEvent::Released));
        assert!(!filter.accept(HotkeyEvent::Released));
    }
}
