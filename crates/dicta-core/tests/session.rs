mod support;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use dicta_core::error::CoreError;
use dicta_core::model::{DictationMode, Hotkey, Language, Replacement, Settings};
use dicta_core::ports::SessionEvent;
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};
use dicta_core::state::{SessionError, SessionState};
use support::{
    ChannelObserver, FakeAudioSource, FakeHotkeyListener, FakeTextInserter, FakeTranscriber, Gate,
    InMemoryHistoryRepository, InMemorySettingsRepository, TIMEOUT, next_event,
};

/// Falsos de una sesión. La prueba cambia los que necesita antes de `start`.
struct Fakes {
    settings: Settings,
    config: SessionConfig,
    audio: FakeAudioSource,
    transcriber: FakeTranscriber,
    inserter: FakeTextInserter,
    hotkeys: FakeHotkeyListener,
    history: InMemoryHistoryRepository,
}

impl Fakes {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            config: SessionConfig::default(),
            audio: FakeAudioSource::new(),
            // Whisper suele devolver el texto con un espacio al inicio.
            transcriber: FakeTranscriber::returning(" Hola mundo."),
            inserter: FakeTextInserter::new(),
            hotkeys: FakeHotkeyListener::new(),
            history: InMemoryHistoryRepository::new(),
        }
    }

    fn try_start(&self) -> (Result<DictationSession, CoreError>, Receiver<SessionEvent>) {
        let (observer, events) = ChannelObserver::new();
        let ports = SessionPorts {
            audio: Box::new(self.audio.clone()),
            transcriber: Box::new(self.transcriber.clone()),
            inserter: Box::new(self.inserter.clone()),
            hotkeys: Box::new(self.hotkeys.clone()),
            settings: Box::new(InMemorySettingsRepository::new(self.settings.clone())),
            history: Box::new(self.history.clone()),
            observer: Box::new(observer),
        };
        (DictationSession::start(ports, self.config), events)
    }

    fn start(&self) -> (DictationSession, Receiver<SessionEvent>) {
        let (session, events) = self.try_start();
        let Ok(session) = session else {
            panic!("la sesión no arrancó");
        };
        (session, events)
    }

    /// Dicta en modo mantener: pulsa y suelta el atajo.
    fn dictate(&self) {
        self.hotkeys.press();
        self.hotkeys.release();
    }
}

/// Lo que la prueba compara de cada evento. De `HistoryAdded` solo compara el texto.
#[derive(Debug, PartialEq)]
enum Seen {
    State(SessionState),
    History(String),
}

fn seen(event: SessionEvent) -> Seen {
    match event {
        SessionEvent::StateChanged(state) => Seen::State(state),
        SessionEvent::HistoryAdded(entry) => Seen::History(entry.text),
    }
}

/// Eventos hasta volver a `Idle`, incluido.
fn until_idle(events: &Receiver<SessionEvent>) -> Vec<Seen> {
    let mut seen_events = Vec::new();
    loop {
        let event = seen(next_event(events));
        let idle = event == Seen::State(SessionState::Idle);
        seen_events.push(event);
        if idle {
            return seen_events;
        }
    }
}

fn successful_dictation(text: &str) -> Vec<Seen> {
    vec![
        Seen::State(SessionState::Recording),
        Seen::State(SessionState::Transcribing),
        Seen::History(text.to_string()),
        Seen::State(SessionState::Inserting),
        Seen::State(SessionState::Idle),
    ]
}

fn dictionary(pairs: &[(&str, &str)]) -> Vec<Replacement> {
    pairs
        .iter()
        .map(|(from, to)| Replacement {
            from: (*from).to_string(),
            to: (*to).to_string(),
        })
        .collect()
}

#[test]
fn rf01_hold_dictation_inserts_text_and_returns_to_idle() {
    let fakes = Fakes::new();
    let (_session, events) = fakes.start();

    assert_eq!(
        fakes.hotkeys.hotkey(),
        Some(Hotkey("Ctrl+Alt+Space".to_string()))
    );

    fakes.hotkeys.press();
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Recording)
    );
    fakes.hotkeys.release();

    assert_eq!(
        until_idle(&events),
        successful_dictation("Hola mundo.")[1..]
    );
    assert_eq!(fakes.inserter.texts(), ["Hola mundo."]);
    assert_eq!(fakes.history.texts(), ["Hola mundo."]);
}

#[test]
fn rf10_toggle_dictation_inserts_text_and_returns_to_idle() {
    let mut fakes = Fakes::new();
    fakes.settings.mode = DictationMode::Toggle;
    let (_session, events) = fakes.start();

    fakes.hotkeys.press();
    // En modo alternar, soltar el atajo no termina la grabación.
    fakes.hotkeys.release();
    fakes.hotkeys.press();
    fakes.hotkeys.release();

    assert_eq!(until_idle(&events), successful_dictation("Hola mundo."));
    assert_eq!(fakes.inserter.texts(), ["Hola mundo."]);
}

#[test]
fn rf01_ignores_hotkey_while_transcribing() {
    let gate = Gate::default();
    let mut fakes = Fakes::new();
    fakes.transcriber = FakeTranscriber::returning("Hola mundo.").gated(&gate);
    let (_session, events) = fakes.start();

    fakes.dictate();
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Recording)
    );
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Transcribing)
    );

    // El transcriptor espera la compuerta: estos eventos llegan en `Transcribing`.
    fakes.dictate();
    fakes.dictate();
    gate.open();

    assert_eq!(
        until_idle(&events),
        successful_dictation("Hola mundo.")[2..]
    );
    assert_eq!(fakes.audio.starts(), 1);
    assert_eq!(fakes.inserter.texts(), ["Hola mundo."]);
    // Los eventos descartados no quedaron en cola para después.
    assert_eq!(events.try_recv().ok(), None);
}

#[test]
fn rf03_requests_spanish_transcription() {
    let fakes = Fakes::new();
    let (_session, events) = fakes.start();

    fakes.dictate();
    until_idle(&events);

    assert_eq!(fakes.transcriber.calls(), [(Language::Spanish, None)]);
}

#[test]
fn rf11_passes_dictionary_terms_as_initial_prompt() {
    let mut fakes = Fakes::new();
    fakes.settings.dictionary = dictionary(&[("punto y aparte", "\n"), ("dicta mi", "dicta-me")]);
    let (_session, events) = fakes.start();

    fakes.dictate();
    until_idle(&events);

    assert_eq!(
        fakes.transcriber.calls(),
        [(Language::Spanish, Some("dicta-me".to_string()))]
    );
}

#[test]
fn rf11_applies_dictionary_before_insert() {
    let mut fakes = Fakes::new();
    fakes.settings.dictionary = dictionary(&[("punto y aparte", "\n"), ("dicta mi", "dicta-me")]);
    fakes.transcriber = FakeTranscriber::returning(" Instala Dicta mi, punto y aparte");
    let (_session, events) = fakes.start();

    fakes.dictate();

    assert_eq!(
        until_idle(&events),
        successful_dictation("Instala dicta-me, \n")
    );
    assert_eq!(fakes.inserter.texts(), ["Instala dicta-me, \n"]);
    assert_eq!(fakes.history.texts(), ["Instala dicta-me, \n"]);
}

#[test]
fn rf02_microphone_failure_reports_error_and_returns_to_idle() {
    let microphone_error = Seen::State(SessionState::Error(SessionError::Microphone));

    // Falla al empezar a grabar.
    let mut fakes = Fakes::new();
    fakes.audio = FakeAudioSource::failing_start();
    let (_session, events) = fakes.start();
    fakes.hotkeys.press();
    assert_eq!(
        until_idle(&events),
        [microphone_error, Seen::State(SessionState::Idle)]
    );

    // Falla al terminar de grabar.
    let microphone_error = Seen::State(SessionState::Error(SessionError::Microphone));
    let mut fakes = Fakes::new();
    fakes.audio = FakeAudioSource::failing_stop();
    let (_session, events) = fakes.start();
    fakes.dictate();
    assert_eq!(
        until_idle(&events),
        [
            Seen::State(SessionState::Recording),
            microphone_error,
            Seen::State(SessionState::Idle),
        ]
    );
    assert!(fakes.transcriber.calls().is_empty());
    assert!(fakes.inserter.texts().is_empty());
}

#[test]
fn rf03_empty_transcript_reports_no_speech() {
    let mut fakes = Fakes::new();
    fakes.transcriber = FakeTranscriber::returning("  \n ");
    let (_session, events) = fakes.start();

    fakes.dictate();

    assert_eq!(
        until_idle(&events),
        [
            Seen::State(SessionState::Recording),
            Seen::State(SessionState::Transcribing),
            Seen::State(SessionState::Error(SessionError::NoSpeech)),
            Seen::State(SessionState::Idle),
        ]
    );
    assert!(fakes.inserter.texts().is_empty());
    assert!(fakes.history.texts().is_empty());
}

#[test]
fn rf03_transcriber_failure_reports_error() {
    let mut fakes = Fakes::new();
    fakes.transcriber = FakeTranscriber::failing();
    let (_session, events) = fakes.start();

    fakes.dictate();

    assert_eq!(
        until_idle(&events),
        [
            Seen::State(SessionState::Recording),
            Seen::State(SessionState::Transcribing),
            Seen::State(SessionState::Error(SessionError::Transcription)),
            Seen::State(SessionState::Idle),
        ]
    );
    assert!(fakes.inserter.texts().is_empty());
}

#[test]
fn rnf08_paste_failure_keeps_text_in_history() {
    let mut fakes = Fakes::new();
    fakes.inserter = FakeTextInserter::failing();
    let (_session, events) = fakes.start();

    fakes.dictate();

    assert_eq!(
        until_idle(&events),
        [
            Seen::State(SessionState::Recording),
            Seen::State(SessionState::Transcribing),
            Seen::History("Hola mundo.".to_string()),
            Seen::State(SessionState::Inserting),
            Seen::State(SessionState::Error(SessionError::Paste)),
            Seen::State(SessionState::Idle),
        ]
    );
    assert_eq!(fakes.history.texts(), ["Hola mundo."]);
}

#[test]
fn rf01_start_fails_when_hotkey_cannot_register() {
    let mut fakes = Fakes::new();
    fakes.hotkeys = FakeHotkeyListener::failing();

    let (session, events) = fakes.try_start();

    assert!(matches!(session, Err(CoreError::Hotkey(_))));
    // Ningún hilo se quedó con el observador.
    assert_eq!(
        events.recv_timeout(TIMEOUT),
        Err(RecvTimeoutError::Disconnected)
    );
    assert_eq!(fakes.audio.starts(), 0);
}

#[test]
fn rf01_session_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DictationSession>();
}

#[test]
fn rnf09_drop_stops_session_threads() {
    let fakes = Fakes::new();
    let (session, events) = fakes.start();

    fakes.hotkeys.press();
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Recording)
    );

    drop(session);

    // El hilo de control terminó y soltó el observador.
    assert_eq!(
        events.recv_timeout(TIMEOUT),
        Err(RecvTimeoutError::Disconnected)
    );
    // Después de soltar la sesión, el atajo no hace nada.
    fakes.dictate();
    assert_eq!(fakes.audio.starts(), 1);
    // La grabación en curso se descartó sin transcribirla.
    assert!(fakes.transcriber.calls().is_empty());
    assert!(fakes.inserter.texts().is_empty());
}

#[test]
fn rnf08_drop_finishes_dictation_in_progress() {
    let gate = Gate::default();
    let mut fakes = Fakes::new();
    fakes.transcriber = FakeTranscriber::returning("Hola mundo.").gated(&gate);
    let (session, events) = fakes.start();

    fakes.dictate();
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Recording)
    );
    assert_eq!(
        seen(next_event(&events)),
        Seen::State(SessionState::Transcribing)
    );

    // La compuerta se abre desde otro hilo mientras `drop` espera la transcripción.
    let opener = {
        let gate = gate.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            gate.open();
        })
    };
    drop(session);

    // Al volver de `drop`, el texto ya está en el historial y pegado.
    assert_eq!(fakes.history.texts(), ["Hola mundo."]);
    assert_eq!(fakes.inserter.texts(), ["Hola mundo."]);
    opener.join().expect("el hilo de la compuerta terminó");
}

#[test]
fn rf06_paused_session_ignores_hotkey() {
    let fakes = Fakes::new();
    let (session, events) = fakes.start();

    session.pause();
    assert_eq!(seen(next_event(&events)), Seen::State(SessionState::Paused));

    fakes.dictate();
    session.resume();

    // El siguiente evento es la reanudación: el atajo no empezó a grabar.
    assert_eq!(seen(next_event(&events)), Seen::State(SessionState::Idle));
    assert_eq!(fakes.audio.starts(), 0);
    // Los eventos descartados no quedaron en cola para después.
    assert_eq!(events.try_recv().ok(), None);
}

#[test]
fn rf06_resumed_session_accepts_hotkey() {
    let fakes = Fakes::new();
    let (session, events) = fakes.start();

    session.pause();
    session.resume();
    assert_eq!(
        until_idle(&events),
        [
            Seen::State(SessionState::Paused),
            Seen::State(SessionState::Idle)
        ]
    );

    fakes.dictate();

    assert_eq!(until_idle(&events), successful_dictation("Hola mundo."));
    assert_eq!(fakes.inserter.texts(), ["Hola mundo."]);
}

#[test]
fn rf10_recording_stops_at_time_limit() {
    for mode in [DictationMode::Hold, DictationMode::Toggle] {
        let mut fakes = Fakes::new();
        fakes.settings.mode = mode;
        fakes.config.max_recording = Duration::from_millis(50);
        let (_session, events) = fakes.start();

        // Solo pulsa: ni suelta el atajo ni lo vuelve a pulsar.
        fakes.hotkeys.press();

        assert_eq!(
            until_idle(&events),
            successful_dictation("Hola mundo."),
            "modo {mode:?}"
        );
        assert_eq!(fakes.inserter.texts(), ["Hola mundo."], "modo {mode:?}");
    }
}
