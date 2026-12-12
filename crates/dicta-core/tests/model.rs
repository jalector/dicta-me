use std::time::Duration;

use dicta_core::error::CoreError;
use dicta_core::model::{AudioBuffer, DictationMode, Hotkey, ModelChoice, Settings};

#[test]
fn rf01_default_hotkey_is_ctrl_alt_space() {
    assert_eq!(
        Settings::default().hotkey,
        Hotkey("Ctrl+Alt+Space".to_string())
    );
}

#[test]
fn rf01_default_mode_is_hold() {
    assert_eq!(Settings::default().mode, DictationMode::Hold);
}

#[test]
fn rf07_default_model_is_fast() {
    assert_eq!(Settings::default().model, ModelChoice::Fast);
}

#[test]
fn rf02_default_microphone_is_system_default() {
    assert_eq!(Settings::default().microphone, None);
}

#[test]
fn rf02_audio_buffer_duration_uses_16_khz() {
    assert_eq!(AudioBuffer::SAMPLE_RATE, 16_000);

    let one_second = AudioBuffer {
        samples: vec![0.0; 16_000],
    };
    let half_second = AudioBuffer {
        samples: vec![0.0; 8_000],
    };

    assert_eq!(one_second.duration(), Duration::from_secs(1));
    assert_eq!(half_second.duration(), Duration::from_millis(500));
    assert_eq!(AudioBuffer::default().duration(), Duration::ZERO);
}

#[test]
fn rnf09_core_error_displays_spanish_message() {
    let cases = [
        (
            CoreError::Audio("sin dispositivo".to_string()),
            "Error del micrófono: sin dispositivo",
        ),
        (
            CoreError::Transcription("modelo dañado".to_string()),
            "Error al transcribir: modelo dañado",
        ),
        (
            CoreError::Insertion("ventana cerrada".to_string()),
            "Error al pegar el texto: ventana cerrada",
        ),
        (
            CoreError::Hotkey("atajo ocupado".to_string()),
            "No se pudo registrar el atajo: atajo ocupado",
        ),
        (
            CoreError::Storage("disco lleno".to_string()),
            "Error al leer o guardar datos: disco lleno",
        ),
    ];

    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}
