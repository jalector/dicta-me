//! Lógica de `dicta-cli`: dicta con una `DictationSession` real y mide la latencia
//! de cada dictado (RNF-01, ADR 0016). `wer` y `corpus` miden la precisión del modelo
//! preciso (RNF-02, ADR 0027).
//!
//! La CLI es una segunda raíz de composición, solo para medir. Usa los adaptadores
//! reales de voz a texto, micrófono y pegado, y reemplaza el atajo, los ajustes y el
//! historial por versiones en memoria. Nunca escribe audio en disco (RNF-03).

use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dicta_core::error::CoreError;
use dicta_core::model::{AudioBuffer, HistoryEntry, Hotkey, HotkeyEvent, Settings};
use dicta_core::ports::{
    AudioSource, HistoryRepository, HotkeyCallback, HotkeyListener, SessionEvent, SessionObserver,
    SettingsRepository, TextInserter,
};
use dicta_core::state::{SessionError, SessionState};

pub mod corpus;
pub mod wer;

/// Puerta de latencia: la mediana debe ser de 3 s o menos (RNF-01).
pub const LATENCY_GATE: Duration = Duration::from_secs(3);

// ---------------------------------------------------------------------------
// Medición
// ---------------------------------------------------------------------------

/// Latencia de un dictado, de `Released` a `StateChanged(Idle)`, en tres fases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phases {
    /// De `Released` a `StateChanged(Transcribing)`.
    pub stop: Duration,
    /// De `StateChanged(Transcribing)` a `StateChanged(Inserting)`.
    pub transcribe: Duration,
    /// De `StateChanged(Inserting)` a `StateChanged(Idle)`.
    pub paste: Duration,
}

impl Phases {
    pub fn total(&self) -> Duration {
        self.stop + self.transcribe + self.paste
    }
}

/// Un cambio de estado de la sesión con el momento en que llegó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedState {
    pub state: SessionState,
    pub at: Instant,
}

/// Motivo por el que una corrida no terminó bien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunFailure {
    /// La sesión pasó por `Error` antes de volver a `Idle`.
    Session(SessionError),
    /// La sesión no llegó a este estado.
    Missing(&'static str),
    /// La sesión no respondió a tiempo.
    Timeout(&'static str),
}

impl std::fmt::Display for RunFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunFailure::Session(error) => {
                let phase = match error {
                    SessionError::Microphone => "Grabar: falló el micrófono",
                    SessionError::NoSpeech => "Transcribir: no se reconoció voz",
                    SessionError::Transcription => "Transcribir: falló el modelo de voz",
                    SessionError::Paste => "Pegar: falló el pegado",
                };
                write!(f, "la corrida terminó con error en la fase {phase}")
            }
            RunFailure::Missing(state) => {
                write!(f, "la sesión no pasó por el estado «{state}»")
            }
            RunFailure::Timeout(state) => {
                write!(f, "la sesión no llegó a «{state}» a tiempo")
            }
        }
    }
}

/// Divide la latencia en fases con los cambios de estado que llegaron después de
/// `released`. Falla si la sesión pasó por `Error` o le falta un estado.
pub fn split_phases(released: Instant, states: &[TimedState]) -> Result<Phases, RunFailure> {
    let mut transcribing = None;
    let mut inserting = None;
    for timed in states.iter().filter(|t| t.at >= released) {
        match timed.state {
            SessionState::Error(error) => return Err(RunFailure::Session(error)),
            SessionState::Transcribing if transcribing.is_none() => transcribing = Some(timed.at),
            SessionState::Inserting if inserting.is_none() => inserting = Some(timed.at),
            SessionState::Idle => {
                let transcribing = transcribing.ok_or(RunFailure::Missing("transcribiendo"))?;
                let inserting = inserting.ok_or(RunFailure::Missing("pegando"))?;
                return Ok(Phases {
                    stop: transcribing.saturating_duration_since(released),
                    transcribe: inserting.saturating_duration_since(transcribing),
                    paste: timed.at.saturating_duration_since(inserting),
                });
            }
            _ => {}
        }
    }
    Err(RunFailure::Missing("en reposo"))
}

/// Mediana. Con un número par de valores, el promedio de los dos centrales.
/// Sin valores, cero.
pub fn median(values: &[Duration]) -> Duration {
    let mut sorted = values.to_vec();
    sorted.sort();
    let len = sorted.len();
    match len {
        0 => Duration::ZERO,
        _ if len % 2 == 1 => sorted[len / 2],
        _ => (sorted[len / 2 - 1] + sorted[len / 2]) / 2,
    }
}

/// La puerta pasa si la mediana es de 3 s o menos.
pub fn gate_passes(median: Duration) -> bool {
    median <= LATENCY_GATE
}

/// `true` si `text` contiene `expected`, sin distinguir mayúsculas ni signos de
/// puntuación.
pub fn contains_expected(text: &str, expected: &str) -> bool {
    normalize(text).contains(&normalize(expected))
}

/// Minúsculas, solo letras, números y espacios, y espacios repetidos juntados.
fn normalize(text: &str) -> String {
    let kept: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// Audio fijo
// ---------------------------------------------------------------------------

/// Lee un WAV de 16 kHz y mono, con muestras enteras de 16 bits o flotantes de 32
/// bits. Con otro formato devuelve un error en español.
pub fn read_wav<R: Read>(reader: R) -> Result<AudioBuffer, String> {
    let mut wav = hound::WavReader::new(reader).map_err(|e| format!("WAV no válido: {e}"))?;
    let spec = wav.spec();
    if spec.sample_rate != AudioBuffer::SAMPLE_RATE || spec.channels != 1 {
        return Err(format!(
            "el WAV debe ser de 16 kHz y mono; es de {} Hz y {} canales",
            spec.sample_rate, spec.channels
        ));
    }
    let samples = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => wav
            .samples::<i16>()
            .map(|s| s.map(|s| f32::from(s) / 32_768.0))
            .collect::<Result<Vec<_>, _>>(),
        (hound::SampleFormat::Float, 32) => wav.samples::<f32>().collect(),
        (format, bits) => {
            return Err(format!(
                "el WAV debe tener muestras de 16 bits enteras o de 32 bits flotantes; tiene {bits} bits ({format:?})"
            ));
        }
    }
    .map_err(|e| format!("no se pudo leer el WAV: {e}"))?;
    Ok(AudioBuffer { samples })
}

/// Lee el WAV de `path` con [`read_wav`].
pub fn read_wav_file(path: &Path) -> Result<AudioBuffer, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
    read_wav(std::io::BufReader::new(file))
}

// ---------------------------------------------------------------------------
// Puertos de la CLI
// ---------------------------------------------------------------------------

/// Audio fijo: `stop` devuelve siempre el mismo audio, como si se hubiera grabado.
pub struct FixedAudioSource {
    audio: AudioBuffer,
}

impl FixedAudioSource {
    pub fn new(audio: AudioBuffer) -> Self {
        Self { audio }
    }
}

impl AudioSource for FixedAudioSource {
    fn start(&mut self) -> Result<(), CoreError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, CoreError> {
        Ok(self.audio.clone())
    }
}

/// Atajo simulado: guarda el callback de la sesión. [`HotkeyTrigger`] lo llama.
pub struct SimulatedHotkey {
    callback: Arc<Mutex<Option<HotkeyCallback>>>,
}

/// Envía `Pressed` y `Released` al atajo simulado.
#[derive(Clone)]
pub struct HotkeyTrigger {
    callback: Arc<Mutex<Option<HotkeyCallback>>>,
}

/// Crea el atajo simulado y su disparador.
pub fn simulated_hotkey() -> (SimulatedHotkey, HotkeyTrigger) {
    let callback = Arc::new(Mutex::new(None));
    (
        SimulatedHotkey {
            callback: Arc::clone(&callback),
        },
        HotkeyTrigger { callback },
    )
}

impl HotkeyListener for SimulatedHotkey {
    fn register(&mut self, _hotkey: Hotkey, on_event: HotkeyCallback) -> Result<(), CoreError> {
        *self
            .callback
            .lock()
            .map_err(|_| CoreError::Hotkey("atajo simulado bloqueado".into()))? = Some(on_event);
        Ok(())
    }
}

impl HotkeyTrigger {
    pub fn send(&self, event: HotkeyEvent) {
        if let Ok(callback) = self.callback.lock()
            && let Some(callback) = callback.as_ref()
        {
            callback(event);
        }
    }
}

/// Ajustes fijos: siempre `Settings::default()`.
pub struct DefaultSettings;

impl SettingsRepository for DefaultSettings {
    fn load(&self) -> Result<Settings, CoreError> {
        Ok(Settings::default())
    }

    fn save(&self, _settings: &Settings) -> Result<(), CoreError> {
        Ok(())
    }
}

/// Historial en memoria, con la entrada más reciente primero.
#[derive(Default)]
pub struct MemoryHistory {
    entries: Mutex<Vec<HistoryEntry>>,
}

impl HistoryRepository for MemoryHistory {
    fn append(&self, entry: HistoryEntry) -> Result<(), CoreError> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| CoreError::Storage("historial bloqueado".into()))?;
        entries.insert(0, entry);
        entries.truncate(20);
        Ok(())
    }

    fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| CoreError::Storage("historial bloqueado".into()))?;
        Ok(entries.iter().take(limit).cloned().collect())
    }
}

/// Pegado que no hace nada, para medir en local sin pegar en la terminal.
pub struct NoPaste;

impl TextInserter for NoPaste {
    fn insert(&self, _text: &str) -> Result<(), CoreError> {
        Ok(())
    }
}

/// Evento de la sesión con el momento en que llegó.
pub type TimedEvent = (SessionEvent, Instant);

/// Observador que reenvía cada evento, con su momento, por un canal.
pub struct ChannelObserver {
    events: Sender<TimedEvent>,
}

impl ChannelObserver {
    pub fn new(events: Sender<TimedEvent>) -> Self {
        Self { events }
    }
}

impl SessionObserver for ChannelObserver {
    fn notify(&self, event: SessionEvent) {
        let _ = self.events.send((event, Instant::now()));
    }
}

// ---------------------------------------------------------------------------
// Corrida
// ---------------------------------------------------------------------------

/// Resultado de una corrida que terminó en `Idle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    pub phases: Phases,
    /// Texto que la sesión guardó en el historial.
    pub text: String,
}

/// Espera máxima para cada cambio de estado.
const STEP_TIMEOUT: Duration = Duration::from_secs(120);

/// Hace un dictado: envía `Pressed`, espera a `Recording`, graba durante `hold`,
/// envía `Released` y espera a `Idle`.
pub fn run_once(
    trigger: &HotkeyTrigger,
    events: &Receiver<TimedEvent>,
    hold: Duration,
) -> Result<RunResult, RunFailure> {
    // Descarta avisos de una corrida anterior.
    while events.try_recv().is_ok() {}

    trigger.send(HotkeyEvent::Pressed);
    loop {
        match next_state(events, "grabando")? {
            (SessionState::Recording, _) => break,
            (SessionState::Error(error), _) => return Err(RunFailure::Session(error)),
            _ => {}
        }
    }

    std::thread::sleep(hold);
    let released = Instant::now();
    trigger.send(HotkeyEvent::Released);

    let mut states = Vec::new();
    let mut text = String::new();
    loop {
        let (event, at) = match events.recv_timeout(STEP_TIMEOUT) {
            Ok(timed) => timed,
            Err(RecvTimeoutError::Timeout) => return Err(RunFailure::Timeout("en reposo")),
            Err(RecvTimeoutError::Disconnected) => return Err(RunFailure::Missing("en reposo")),
        };
        match event {
            SessionEvent::HistoryAdded(entry) => text = entry.text,
            SessionEvent::StateChanged(state) => {
                states.push(TimedState { state, at });
                if state == SessionState::Idle {
                    break;
                }
            }
        }
    }
    let phases = split_phases(released, &states)?;
    Ok(RunResult { phases, text })
}

fn next_state(
    events: &Receiver<TimedEvent>,
    waiting_for: &'static str,
) -> Result<(SessionState, Instant), RunFailure> {
    loop {
        match events.recv_timeout(STEP_TIMEOUT) {
            Ok((SessionEvent::StateChanged(state), at)) => return Ok((state, at)),
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => return Err(RunFailure::Timeout(waiting_for)),
            Err(RecvTimeoutError::Disconnected) => return Err(RunFailure::Missing(waiting_for)),
        }
    }
}

// ---------------------------------------------------------------------------
// Informe
// ---------------------------------------------------------------------------

fn seconds(duration: Duration) -> String {
    format!("{:.2} s", duration.as_secs_f64())
}

/// Mediana de cada fase y del total.
fn medians(runs: &[Phases]) -> [Duration; 4] {
    let column = |f: fn(&Phases) -> Duration| median(&runs.iter().map(f).collect::<Vec<_>>());
    [
        column(|p| p.stop),
        column(|p| p.transcribe),
        column(|p| p.paste),
        column(Phases::total),
    ]
}

/// Tabla de texto para la terminal: cada corrida con sus fases y la mediana.
pub fn format_table(runs: &[Phases]) -> String {
    let mut out = format!(
        "{:<9} {:>9} {:>12} {:>9} {:>9}\n",
        "Corrida", "Detener", "Transcribir", "Pegar", "Total"
    );
    for (i, run) in runs.iter().enumerate() {
        out.push_str(&format!(
            "{:<9} {:>9} {:>12} {:>9} {:>9}\n",
            i + 1,
            seconds(run.stop),
            seconds(run.transcribe),
            seconds(run.paste),
            seconds(run.total())
        ));
    }
    let [stop, transcribe, paste, total] = medians(runs);
    out.push_str(&format!(
        "{:<9} {:>9} {:>12} {:>9} {:>9}\n",
        "Mediana",
        seconds(stop),
        seconds(transcribe),
        seconds(paste),
        seconds(total)
    ));
    out
}

/// La misma tabla en Markdown, con el resultado de la puerta y el texto transcrito.
pub fn format_markdown(runs: &[Phases], text: &str, passed: bool) -> String {
    let mut out = String::from("## Puerta de latencia (RNF-01)\n\n");
    out.push_str("| Corrida | Detener | Transcribir | Pegar | Total |\n");
    out.push_str("| --- | --- | --- | --- | --- |\n");
    for (i, run) in runs.iter().enumerate() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            i + 1,
            seconds(run.stop),
            seconds(run.transcribe),
            seconds(run.paste),
            seconds(run.total())
        ));
    }
    let [stop, transcribe, paste, total] = medians(runs);
    out.push_str(&format!(
        "| **Mediana** | {} | {} | {} | **{}** |\n\n",
        seconds(stop),
        seconds(transcribe),
        seconds(paste),
        seconds(total)
    ));
    let verdict = if passed { "pasa" } else { "no pasa" };
    out.push_str(&format!(
        "Resultado: **{verdict}** (límite: {}).\n\nTexto transcrito: {text}\n",
        seconds(LATENCY_GATE)
    ));
    out
}
