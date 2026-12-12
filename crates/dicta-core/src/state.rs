//! Máquina de estados de la sesión de dictado (sección 6.2 de la especificación).
//!
//! Es una función pura: no graba, no transcribe ni avisa a nadie. `DictationSession`
//! la consulta en cada entrada y ejecuta los efectos de la transición.

use crate::model::{DictationMode, HotkeyEvent};

/// Estado de la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// Esperando el atajo.
    Idle,
    /// Grabando el micrófono.
    Recording,
    /// Convirtiendo el audio en texto.
    Transcribing,
    /// Pegando el texto en la app activa.
    Inserting,
    /// Algo falló. Es transitorio: la sesión lo avisa y vuelve a `Idle`.
    Error(SessionError),
    /// Pausada desde la bandeja (RF-06). Ignora el atajo.
    Paused,
}

/// Motivo de un `SessionState::Error` (sección 5 de la especificación).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// No se pudo abrir o usar el micrófono.
    Microphone,
    /// La transcripción no tiene texto.
    NoSpeech,
    /// Falló el modelo de voz.
    Transcription,
    /// Falló el pegado. El texto ya está en el historial (RNF-08).
    Paste,
}

/// Algo que le ocurre a la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionInput {
    /// El usuario pulsó o soltó el atajo.
    Hotkey(HotkeyEvent),
    /// La grabación llegó a su duración máxima.
    RecordingLimitReached,
    /// El micrófono falló al empezar o al terminar de grabar.
    AudioFailed,
    /// Hay texto y ya está guardado en el historial.
    TranscriptReady,
    /// La transcripción no tiene texto.
    NoSpeech,
    /// El modelo de voz devolvió un error.
    TranscriptionFailed,
    /// El texto quedó pegado.
    Inserted,
    /// El pegado falló.
    PasteFailed,
    /// La sesión ya avisó del error.
    ErrorReported,
    /// El usuario pausó la sesión.
    Pause,
    /// El usuario reanudó la sesión.
    Resume,
}

/// Siguiente estado, o `None` si la entrada se ignora en ese estado.
pub fn next(
    state: &SessionState,
    input: &SessionInput,
    mode: DictationMode,
) -> Option<SessionState> {
    use DictationMode::{Hold, Toggle};
    use HotkeyEvent::{Pressed, Released};
    use SessionInput as In;
    use SessionState as St;

    let next = match (state, input, mode) {
        (St::Idle, In::Hotkey(Pressed), _) => St::Recording,
        (St::Idle, In::AudioFailed, _) => St::Error(SessionError::Microphone),
        (St::Idle, In::Pause, _) => St::Paused,
        (St::Recording, In::Hotkey(Released), Hold) => St::Transcribing,
        (St::Recording, In::Hotkey(Pressed), Toggle) => St::Transcribing,
        (St::Recording, In::RecordingLimitReached, _) => St::Transcribing,
        (St::Recording, In::AudioFailed, _) => St::Error(SessionError::Microphone),
        (St::Transcribing, In::TranscriptReady, _) => St::Inserting,
        (St::Transcribing, In::NoSpeech, _) => St::Error(SessionError::NoSpeech),
        (St::Transcribing, In::TranscriptionFailed, _) => St::Error(SessionError::Transcription),
        (St::Inserting, In::Inserted, _) => St::Idle,
        (St::Inserting, In::PasteFailed, _) => St::Error(SessionError::Paste),
        (St::Error(_), In::ErrorReported, _) => St::Idle,
        (St::Paused, In::Resume, _) => St::Idle,
        _ => return None,
    };
    Some(next)
}
