//! Sesión de dictado: orquesta un dictado completo a través de los puertos (ADR 0010).
//!
//! Usa dos hilos unidos por canales:
//!
//! - **Control**: dueño del estado, de `AudioSource` y de `SessionObserver`. Recibe
//!   los eventos del atajo, la pausa, la reanudación y los resultados de la
//!   transcripción por un solo canal, así que los procesa en el orden en que llegan.
//!   Corta la grabación al llegar a `SessionConfig::max_recording` (ADR 0011). Es el
//!   único que avisa al observador.
//! - **Transcripción**: dueño de `Transcriber`, `TextInserter`, `HistoryRepository` y
//!   una copia del diccionario. Transcribe, guarda en el historial y pega, sin
//!   bloquear al hilo de control.

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use crate::dictionary;
use crate::error::CoreError;
use crate::model::{AudioBuffer, DictationMode, HistoryEntry, Language, Replacement};
use crate::ports::{
    AudioSource, HistoryRepository, HotkeyListener, SessionEvent, SessionObserver,
    SettingsRepository, TextInserter, Transcriber,
};
use crate::state::{SessionInput, SessionState, next};

/// Adaptadores que la raíz de composición inyecta en la sesión.
pub struct SessionPorts {
    pub audio: Box<dyn AudioSource>,
    pub transcriber: Box<dyn Transcriber>,
    pub inserter: Box<dyn TextInserter>,
    pub hotkeys: Box<dyn HotkeyListener>,
    pub settings: Box<dyn SettingsRepository>,
    pub history: Box<dyn HistoryRepository>,
    pub observer: Box<dyn SessionObserver>,
}

/// Configuración de la sesión que no viene de los ajustes del usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConfig {
    /// Duración máxima de una grabación, en ambos modos (ADR 0011).
    pub max_recording: Duration,
}

impl Default for SessionConfig {
    /// Corta la grabación a los 5 minutos.
    fn default() -> Self {
        Self {
            max_recording: Duration::from_secs(5 * 60),
        }
    }
}

/// Sesión de dictado en marcha. Es `Send + Sync`, para guardarla en el estado de Tauri.
///
/// Al soltarla, descarta una grabación en curso, detiene sus hilos y los espera.
pub struct DictationSession {
    control: Sender<ControlMessage>,
    control_thread: Option<JoinHandle<()>>,
    transcription_thread: Option<JoinHandle<()>>,
    /// El atajo queda registrado mientras exista el adaptador. El `Mutex` solo hace
    /// que la sesión sea `Sync`: nadie lo usa después de registrar el atajo.
    _hotkeys: Mutex<Box<dyn HotkeyListener>>,
}

impl DictationSession {
    /// Carga los ajustes, registra el atajo y arranca los hilos de control y de
    /// transcripción. Si falla la carga o el registro, devuelve el error sin
    /// arrancar ningún hilo.
    pub fn start(ports: SessionPorts, config: SessionConfig) -> Result<Self, CoreError> {
        let SessionPorts {
            audio,
            transcriber,
            inserter,
            mut hotkeys,
            settings,
            history,
            observer,
        } = ports;

        let settings = settings.load()?;
        let (control_sender, control_receiver) = mpsc::channel();

        let hotkey_sender = control_sender.clone();
        hotkeys.register(
            settings.hotkey.clone(),
            Box::new(move |event| {
                // Nunca bloquea: solo deja el evento en el canal del hilo de control.
                // Si la sesión ya terminó, el evento se descarta.
                let _ = hotkey_sender.send(ControlMessage::Input(SessionInput::Hotkey(event)));
            }),
        )?;

        let (job_sender, job_receiver) = mpsc::channel();
        let transcription = Transcription {
            transcriber,
            inserter,
            history,
            dictionary: settings.dictionary,
            control: control_sender.clone(),
        };
        let control = Control {
            state: SessionState::Idle,
            mode: settings.mode,
            max_recording: config.max_recording,
            recording_deadline: None,
            audio,
            observer,
            jobs: job_sender,
        };

        let transcription_thread = thread::Builder::new()
            .name("dicta-transcription".to_string())
            .spawn(move || transcription.run(job_receiver))
            .expect("no se pudo crear el hilo de transcripción");
        let control_thread = thread::Builder::new()
            .name("dicta-control".to_string())
            .spawn(move || control.run(control_receiver))
            .expect("no se pudo crear el hilo de control");

        Ok(Self {
            control: control_sender,
            control_thread: Some(control_thread),
            transcription_thread: Some(transcription_thread),
            _hotkeys: Mutex::new(hotkeys),
        })
    }

    /// Pausa la sesión desde la bandeja (RF-06). Solo tiene efecto en reposo;
    /// mientras está pausada, ignora el atajo.
    pub fn pause(&self) {
        self.send(SessionInput::Pause);
    }

    /// Reanuda una sesión pausada (RF-06).
    pub fn resume(&self) {
        self.send(SessionInput::Resume);
    }

    fn send(&self, input: SessionInput) {
        let _ = self.control.send(ControlMessage::Input(input));
    }
}

impl Drop for DictationSession {
    fn drop(&mut self) {
        let _ = self.control.send(ControlMessage::Shutdown);
        // El hilo de control termina primero. Al terminar suelta el canal de trabajos,
        // y el de transcripción sale después de acabar lo que tenga en curso.
        if let Some(control) = self.control_thread.take() {
            let _ = control.join();
        }
        if let Some(transcription) = self.transcription_thread.take() {
            let _ = transcription.join();
        }
    }
}

/// Mensaje para el hilo de control.
enum ControlMessage {
    Input(SessionInput),
    /// Hay texto. Lleva la entrada del historial si `append` la guardó.
    TranscriptReady(Option<HistoryEntry>),
    Shutdown,
}

/// Estado y adaptadores del hilo de control.
struct Control {
    state: SessionState,
    mode: DictationMode,
    max_recording: Duration,
    /// Momento en que se corta la grabación en curso. `None` si no hay límite
    /// representable, porque `max_recording` es enorme.
    recording_deadline: Option<Instant>,
    audio: Box<dyn AudioSource>,
    observer: Box<dyn SessionObserver>,
    jobs: Sender<AudioBuffer>,
}

impl Control {
    fn run(mut self, messages: Receiver<ControlMessage>) {
        while let Some(message) = self.receive(&messages) {
            match message {
                ControlMessage::Input(input) => self.handle(input),
                ControlMessage::TranscriptReady(entry) => self.transcript_ready(entry),
                ControlMessage::Shutdown => break,
            }
        }
        self.discard_recording();
    }

    /// Siguiente mensaje. Mientras graba, espera solo el tiempo que le queda a la
    /// grabación; si se cumple, devuelve `RecordingLimitReached`.
    fn receive(&self, messages: &Receiver<ControlMessage>) -> Option<ControlMessage> {
        match (self.state, self.recording_deadline) {
            (SessionState::Recording, Some(deadline)) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match messages.recv_timeout(remaining) {
                    Ok(message) => Some(message),
                    Err(RecvTimeoutError::Timeout) => {
                        Some(ControlMessage::Input(SessionInput::RecordingLimitReached))
                    }
                    Err(RecvTimeoutError::Disconnected) => None,
                }
            }
            _ => messages.recv().ok(),
        }
    }

    /// Calcula la transición con `next` y ejecuta sus efectos. Las entradas que la
    /// máquina ignora, como el atajo mientras se transcribe, se descartan aquí.
    fn handle(&mut self, input: SessionInput) {
        let Some(target) = next(&self.state, &input, self.mode) else {
            return;
        };
        match target {
            SessionState::Recording => match self.audio.start() {
                Ok(()) => {
                    self.recording_deadline = Instant::now().checked_add(self.max_recording);
                    self.enter(target);
                }
                Err(_) => self.handle(SessionInput::AudioFailed),
            },
            SessionState::Transcribing => match self.audio.stop() {
                Ok(audio) => {
                    self.enter(target);
                    // El audio solo viaja por el canal; nunca se escribe en disco (RNF-03).
                    let _ = self.jobs.send(audio);
                }
                Err(_) => self.handle(SessionInput::AudioFailed),
            },
            SessionState::Error(_) => {
                // El error es transitorio: se avisa y la sesión vuelve a `Idle`.
                self.enter(target);
                self.handle(SessionInput::ErrorReported);
            }
            _ => self.enter(target),
        }
    }

    fn transcript_ready(&mut self, entry: Option<HistoryEntry>) {
        if next(&self.state, &SessionInput::TranscriptReady, self.mode).is_none() {
            return;
        }
        if let Some(entry) = entry {
            self.observer.notify(SessionEvent::HistoryAdded(entry));
        }
        self.handle(SessionInput::TranscriptReady);
    }

    fn enter(&mut self, state: SessionState) {
        self.state = state;
        self.observer.notify(SessionEvent::StateChanged(state));
    }

    /// Detiene una grabación en curso y suelta el audio sin transcribirlo.
    fn discard_recording(&mut self) {
        if self.state == SessionState::Recording {
            let _ = self.audio.stop();
        }
    }
}

/// Adaptadores del hilo de transcripción.
struct Transcription {
    transcriber: Box<dyn Transcriber>,
    inserter: Box<dyn TextInserter>,
    history: Box<dyn HistoryRepository>,
    dictionary: Vec<Replacement>,
    control: Sender<ControlMessage>,
}

impl Transcription {
    /// Atiende los trabajos hasta que el hilo de control suelta su canal.
    fn run(self, jobs: Receiver<AudioBuffer>) {
        let prompt = dictionary::initial_prompt(&self.dictionary);
        for audio in jobs {
            self.process(audio, prompt.as_deref());
        }
    }

    fn process(&self, audio: AudioBuffer, prompt: Option<&str>) {
        let result = self
            .transcriber
            .transcribe(&audio, Language::Spanish, prompt);
        // El audio se libera en cuanto termina la transcripción (RNF-03).
        drop(audio);

        let Ok(transcript) = result else {
            self.send(ControlMessage::Input(SessionInput::TranscriptionFailed));
            return;
        };
        let text = transcript.text.trim();
        if text.is_empty() {
            self.send(ControlMessage::Input(SessionInput::NoSpeech));
            return;
        }

        let text = dictionary::apply(text, &self.dictionary);
        let entry = HistoryEntry {
            text: text.clone(),
            created_at: SystemTime::now(),
        };
        // Se guarda antes de pegar (RNF-08). Si `append` falla, el texto se pega igual.
        let saved = self.history.append(entry.clone()).is_ok().then_some(entry);
        self.send(ControlMessage::TranscriptReady(saved));

        let outcome = match self.inserter.insert(&text) {
            Ok(()) => SessionInput::Inserted,
            Err(_) => SessionInput::PasteFailed,
        };
        self.send(ControlMessage::Input(outcome));
    }

    /// Si el hilo de control ya terminó, el mensaje se descarta.
    fn send(&self, message: ControlMessage) {
        let _ = self.control.send(message);
    }
}
