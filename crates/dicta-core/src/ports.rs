//! Puertos del núcleo (sección 6.4 de la especificación).
//!
//! Toda entrada y salida pasa por uno de estos traits, y cada uno tiene su adaptador
//! fuera del núcleo. Todos exigen `Send`: los hilos de `DictationSession` son dueños
//! de los adaptadores. Un adaptador que envuelve un recurso que no es `Send` (por
//! ejemplo `cpal::Stream`) lo abre en su propio hilo y se comunica con él por canales.

use crate::error::CoreError;
use crate::model::{
    AudioBuffer, HistoryEntry, Hotkey, HotkeyEvent, Language, Settings, Transcript,
};
use crate::state::SessionState;

/// Función que recibe los eventos del atajo. El adaptador la llama desde cualquier hilo.
pub type HotkeyCallback = Box<dyn Fn(HotkeyEvent) + Send + Sync>;

/// Micrófono (RF-02).
///
/// El adaptador elige el micrófono de los ajustes al crearse. El audio solo vive en
/// memoria: nunca se escribe en disco ni sale del equipo (RNF-03).
pub trait AudioSource: Send {
    /// Abre el micrófono y empieza a grabar.
    fn start(&mut self) -> Result<(), CoreError>;

    /// Deja de grabar y devuelve el audio: PCM f32, 16 kHz, mono.
    fn stop(&mut self) -> Result<AudioBuffer, CoreError>;
}

/// Motor de voz a texto (RF-03).
///
/// El adaptador carga el modelo de los ajustes al crearse. La sesión lo llama desde
/// su hilo de transcripción, nunca desde el hilo de la interfaz.
pub trait Transcriber: Send {
    /// Convierte el audio en texto. Si no reconoce nada, devuelve un texto vacío.
    ///
    /// `initial_prompt` lleva los términos del diccionario personal (RF-11).
    fn transcribe(
        &self,
        audio: &AudioBuffer,
        language: Language,
        initial_prompt: Option<&str>,
    ) -> Result<Transcript, CoreError>;
}

/// Inserción del texto en la app activa (RF-04).
pub trait TextInserter: Send {
    /// Pega el texto donde está el cursor. Si falla, el texto ya está en el historial,
    /// y el adaptador lo deja en el portapapeles (RNF-08).
    fn insert(&self, text: &str) -> Result<(), CoreError>;
}

/// Atajo global de teclado (RF-01).
///
/// Contrato: un solo `Pressed` por pulsación física y un solo `Released` al soltar.
/// El adaptador filtra la autorrepetición del teclado. El atajo queda registrado
/// mientras el adaptador exista.
pub trait HotkeyListener: Send {
    /// Registra el atajo y llama `on_event` con cada `Pressed` y `Released`.
    fn register(&mut self, hotkey: Hotkey, on_event: HotkeyCallback) -> Result<(), CoreError>;
}

/// Ajustes del usuario (RF-07).
pub trait SettingsRepository: Send {
    /// Lee los ajustes guardados.
    ///
    /// Contrato: si todavía no hay ajustes guardados, devuelve `Settings::default()`.
    fn load(&self) -> Result<Settings, CoreError>;

    /// Guarda los ajustes para la próxima sesión.
    fn save(&self, settings: &Settings) -> Result<(), CoreError>;
}

/// Historial de textos dictados (RF-09). Nunca guarda el audio.
pub trait HistoryRepository: Send {
    /// Agrega una entrada y conserva como máximo las 20 más recientes.
    fn append(&self, entry: HistoryEntry) -> Result<(), CoreError>;

    /// Devuelve hasta `limit` entradas recientes.
    fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError>;
}

/// Aviso de la sesión hacia la interfaz (patrón Observer, sección 6.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// La sesión pasó a un estado nuevo.
    StateChanged(SessionState),
    /// La sesión guardó un texto en el historial.
    HistoryAdded(HistoryEntry),
}

/// Destino de los avisos de la sesión. En la app, emite eventos de Tauri.
///
/// Solo el hilo de control de la sesión lo llama, así que los eventos llegan en
/// orden. `notify` no debe bloquear: el hilo de control espera a que termine.
pub trait SessionObserver: Send {
    fn notify(&self, event: SessionEvent);
}
