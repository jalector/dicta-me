use dicta_core::model::DictationMode::{self, Hold, Toggle};
use dicta_core::model::HotkeyEvent::{Pressed, Released};
use dicta_core::state::{SessionError, SessionInput, SessionState, next};

const MODES: [DictationMode; 2] = [Hold, Toggle];

const ERRORS: [SessionError; 4] = [
    SessionError::Microphone,
    SessionError::NoSpeech,
    SessionError::Transcription,
    SessionError::Paste,
];

/// Todos los estados posibles. El `match` deja de compilar si se agrega una
/// variante, y obliga a sumarla aquí.
fn all_states() -> Vec<SessionState> {
    let mut states = vec![
        SessionState::Idle,
        SessionState::Recording,
        SessionState::Transcribing,
        SessionState::Inserting,
        SessionState::Paused,
    ];
    states.extend(ERRORS.map(SessionState::Error));
    for state in &states {
        match state {
            SessionState::Idle
            | SessionState::Recording
            | SessionState::Transcribing
            | SessionState::Inserting
            | SessionState::Error(_)
            | SessionState::Paused => {}
        }
    }
    states
}

/// Todas las entradas posibles. El `match` deja de compilar si se agrega una
/// variante, y obliga a sumarla aquí.
fn all_inputs() -> Vec<SessionInput> {
    let inputs = vec![
        SessionInput::Hotkey(Pressed),
        SessionInput::Hotkey(Released),
        SessionInput::RecordingLimitReached,
        SessionInput::AudioFailed,
        SessionInput::TranscriptReady,
        SessionInput::NoSpeech,
        SessionInput::TranscriptionFailed,
        SessionInput::Inserted,
        SessionInput::PasteFailed,
        SessionInput::ErrorReported,
        SessionInput::Pause,
        SessionInput::Resume,
    ];
    for input in &inputs {
        match input {
            SessionInput::Hotkey(_)
            | SessionInput::RecordingLimitReached
            | SessionInput::AudioFailed
            | SessionInput::TranscriptReady
            | SessionInput::NoSpeech
            | SessionInput::TranscriptionFailed
            | SessionInput::Inserted
            | SessionInput::PasteFailed
            | SessionInput::ErrorReported
            | SessionInput::Pause
            | SessionInput::Resume => {}
        }
    }
    inputs
}

/// Las 14 transiciones de la sección 3 del spec 02: estado, entrada, modo
/// (`None` si vale en ambos) y siguiente estado. `Error(_)` se expande a cada motivo.
fn transition_table() -> Vec<(
    SessionState,
    SessionInput,
    Option<DictationMode>,
    SessionState,
)> {
    use SessionInput as In;
    use SessionState as St;

    let mut table = vec![
        (St::Idle, In::Hotkey(Pressed), None, St::Recording),
        (
            St::Idle,
            In::AudioFailed,
            None,
            St::Error(SessionError::Microphone),
        ),
        (St::Idle, In::Pause, None, St::Paused),
        (
            St::Recording,
            In::Hotkey(Released),
            Some(Hold),
            St::Transcribing,
        ),
        (
            St::Recording,
            In::Hotkey(Pressed),
            Some(Toggle),
            St::Transcribing,
        ),
        (
            St::Recording,
            In::RecordingLimitReached,
            None,
            St::Transcribing,
        ),
        (
            St::Recording,
            In::AudioFailed,
            None,
            St::Error(SessionError::Microphone),
        ),
        (St::Transcribing, In::TranscriptReady, None, St::Inserting),
        (
            St::Transcribing,
            In::NoSpeech,
            None,
            St::Error(SessionError::NoSpeech),
        ),
        (
            St::Transcribing,
            In::TranscriptionFailed,
            None,
            St::Error(SessionError::Transcription),
        ),
        (St::Inserting, In::Inserted, None, St::Idle),
        (
            St::Inserting,
            In::PasteFailed,
            None,
            St::Error(SessionError::Paste),
        ),
        (St::Paused, In::Resume, None, St::Idle),
    ];
    table.extend(ERRORS.map(|error| (St::Error(error), In::ErrorReported, None, St::Idle)));
    table
}

#[test]
fn rf01_press_in_idle_starts_recording() {
    for mode in MODES {
        assert_eq!(
            next(&SessionState::Idle, &SessionInput::Hotkey(Pressed), mode),
            Some(SessionState::Recording),
            "modo {mode:?}"
        );
    }
}

#[test]
fn rf01_release_in_hold_mode_starts_transcribing() {
    assert_eq!(
        next(
            &SessionState::Recording,
            &SessionInput::Hotkey(Released),
            Hold
        ),
        Some(SessionState::Transcribing)
    );
    // En modo mantener, solo soltar el atajo termina la grabación.
    assert_eq!(
        next(
            &SessionState::Recording,
            &SessionInput::Hotkey(Pressed),
            Hold
        ),
        None
    );
}

#[test]
fn rf10_press_in_toggle_mode_starts_transcribing() {
    assert_eq!(
        next(
            &SessionState::Recording,
            &SessionInput::Hotkey(Pressed),
            Toggle
        ),
        Some(SessionState::Transcribing)
    );
}

#[test]
fn rf10_release_in_toggle_mode_is_ignored() {
    for state in [SessionState::Idle, SessionState::Recording] {
        assert_eq!(
            next(&state, &SessionInput::Hotkey(Released), Toggle),
            None,
            "estado {state:?}"
        );
    }
}

#[test]
fn rf01_hotkey_is_ignored_while_transcribing_inserting_or_paused() {
    let busy_states = [
        SessionState::Transcribing,
        SessionState::Inserting,
        SessionState::Paused,
    ];
    for state in busy_states {
        for event in [Pressed, Released] {
            for mode in MODES {
                assert_eq!(
                    next(&state, &SessionInput::Hotkey(event), mode),
                    None,
                    "estado {state:?}, evento {event:?}, modo {mode:?}"
                );
            }
        }
    }
}

#[test]
fn rf10_time_limit_starts_transcribing_in_both_modes() {
    for mode in MODES {
        assert_eq!(
            next(
                &SessionState::Recording,
                &SessionInput::RecordingLimitReached,
                mode
            ),
            Some(SessionState::Transcribing),
            "modo {mode:?}"
        );
    }
}

#[test]
fn rf05_errors_return_to_idle_after_report() {
    let failures = [
        (
            SessionState::Idle,
            SessionInput::AudioFailed,
            SessionError::Microphone,
        ),
        (
            SessionState::Recording,
            SessionInput::AudioFailed,
            SessionError::Microphone,
        ),
        (
            SessionState::Transcribing,
            SessionInput::NoSpeech,
            SessionError::NoSpeech,
        ),
        (
            SessionState::Transcribing,
            SessionInput::TranscriptionFailed,
            SessionError::Transcription,
        ),
        (
            SessionState::Inserting,
            SessionInput::PasteFailed,
            SessionError::Paste,
        ),
    ];
    for mode in MODES {
        for (state, input, error) in failures {
            let failed = next(&state, &input, mode);
            assert_eq!(
                failed,
                Some(SessionState::Error(error)),
                "{state:?} + {input:?}"
            );
            assert_eq!(
                next(
                    &SessionState::Error(error),
                    &SessionInput::ErrorReported,
                    mode
                ),
                Some(SessionState::Idle),
                "error {error:?}"
            );
        }
    }
}

#[test]
fn rnf08_paste_failure_ends_in_paste_error() {
    for mode in MODES {
        assert_eq!(
            next(&SessionState::Inserting, &SessionInput::PasteFailed, mode),
            Some(SessionState::Error(SessionError::Paste))
        );
        assert_eq!(
            next(&SessionState::Inserting, &SessionInput::Inserted, mode),
            Some(SessionState::Idle)
        );
    }
}

#[test]
fn rf06_pause_only_from_idle_and_resume_returns_to_idle() {
    for mode in MODES {
        for state in all_states() {
            let paused = next(&state, &SessionInput::Pause, mode);
            let resumed = next(&state, &SessionInput::Resume, mode);
            match state {
                SessionState::Idle => assert_eq!(paused, Some(SessionState::Paused)),
                _ => assert_eq!(paused, None, "pausa en {state:?}"),
            }
            match state {
                SessionState::Paused => assert_eq!(resumed, Some(SessionState::Idle)),
                _ => assert_eq!(resumed, None, "reanudar en {state:?}"),
            }
        }
    }
}

#[test]
fn rf01_unlisted_combinations_are_ignored() {
    let table = transition_table();
    let mut valid = 0;

    for state in all_states() {
        for input in all_inputs() {
            for mode in MODES {
                let expected = table
                    .iter()
                    .find(|(from, on, only_in, _)| {
                        *from == state && *on == input && only_in.is_none_or(|m| m == mode)
                    })
                    .map(|(_, _, _, to)| *to);
                if expected.is_some() {
                    valid += 1;
                }
                assert_eq!(
                    next(&state, &input, mode),
                    expected,
                    "{state:?} + {input:?} en modo {mode:?}"
                );
            }
        }
    }

    // 11 transiciones valen en ambos modos, `Error(_) + ErrorReported` vale para
    // los 4 motivos en ambos modos y 2 transiciones valen en un solo modo.
    assert_eq!(valid, 11 * 2 + 4 * 2 + 2);
}
