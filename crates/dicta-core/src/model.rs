//! Modelos del dominio y ajustes del usuario.

use std::time::{Duration, SystemTime};

/// Audio grabado: PCM f32, 16 kHz, mono. Solo vive en memoria (RNF-03).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    /// Muestras por segundo que entregan los adaptadores de audio (RF-02).
    pub const SAMPLE_RATE: u32 = 16_000;

    /// Duración del audio según el número de muestras.
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(Self::SAMPLE_RATE))
    }
}

/// Idioma del dictado. El MVP solo transcribe español (RF-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Spanish,
}

/// Texto que devuelve el motor de voz, antes de aplicar el diccionario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub text: String,
}

/// Combinación de teclas del atajo, como `"Ctrl+Alt+Space"`.
/// El adaptador la traduce al formato de su plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey(pub String);

/// Evento del atajo global.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    Pressed,
    Released,
}

/// Cómo se usa el atajo para dictar (RF-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationMode {
    /// Mantener el atajo para grabar y soltarlo para transcribir.
    Hold,
    /// Pulsar el atajo una vez para empezar y otra para terminar.
    Toggle,
}

/// Modelo de voz elegido en los ajustes (RF-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelChoice {
    /// `ggml-base-q5_1.bin`.
    Fast,
    /// `ggml-small-q5_1.bin`.
    Accurate,
}

/// Reemplazo del diccionario personal (RF-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// Palabra o frase que se busca en el texto.
    pub from: String,
    /// Texto que se pone en su lugar.
    pub to: String,
}

/// Texto dictado que se guarda en el historial (RF-09). Nunca guarda el audio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub text: String,
    pub created_at: SystemTime,
}

/// Ajustes del usuario (RF-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub hotkey: Hotkey,
    pub mode: DictationMode,
    /// `None`: micrófono predeterminado del sistema.
    pub microphone: Option<String>,
    pub model: ModelChoice,
    pub dictionary: Vec<Replacement>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: Hotkey("Ctrl+Alt+Space".to_string()),
            mode: DictationMode::Hold,
            microphone: None,
            model: ModelChoice::Fast,
            dictionary: Vec::new(),
        }
    }
}
