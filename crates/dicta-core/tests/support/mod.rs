//! Adaptadores falsos para probar el núcleo sin micrófono, modelo de voz ni sistema
//! operativo. Cada falso es `Clone`: la prueba guarda una copia y le da otra a la
//! sesión, y las dos comparten su estado mediante `Arc<Mutex<…>>`.

// Cada binario de prueba usa solo algunos falsos.
#![allow(dead_code)]

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use dicta_core::error::CoreError;
use dicta_core::model::{
    AudioBuffer, HistoryEntry, Hotkey, HotkeyEvent, Language, Settings, Transcript,
};
use dicta_core::ports::{
    AudioSource, HistoryRepository, HotkeyCallback, HotkeyListener, SessionEvent, SessionObserver,
    SettingsRepository, TextInserter, Transcriber,
};

/// Tiempo máximo que una prueba espera un evento de la sesión o una compuerta.
pub const TIMEOUT: Duration = Duration::from_secs(2);

// ---------------------------------------------------------------------------
// Micrófono

#[derive(Default)]
struct AudioState {
    buffer: AudioBuffer,
    fail_start: bool,
    fail_stop: bool,
    starts: usize,
}

/// Devuelve un `AudioBuffer` fijo. Puede fallar en `start` o en `stop`.
#[derive(Clone, Default)]
pub struct FakeAudioSource(Arc<Mutex<AudioState>>);

impl FakeAudioSource {
    /// Micrófono que devuelve un segundo de silencio.
    pub fn new() -> Self {
        Self::with_buffer(AudioBuffer {
            samples: vec![0.0; AudioBuffer::SAMPLE_RATE as usize],
        })
    }

    pub fn with_buffer(buffer: AudioBuffer) -> Self {
        let fake = Self::default();
        fake.0.lock().unwrap().buffer = buffer;
        fake
    }

    pub fn failing_start() -> Self {
        let fake = Self::new();
        fake.0.lock().unwrap().fail_start = true;
        fake
    }

    pub fn failing_stop() -> Self {
        let fake = Self::new();
        fake.0.lock().unwrap().fail_stop = true;
        fake
    }

    /// Cuántas veces se llamó `start`.
    pub fn starts(&self) -> usize {
        self.0.lock().unwrap().starts
    }
}

impl AudioSource for FakeAudioSource {
    fn start(&mut self) -> Result<(), CoreError> {
        let mut state = self.0.lock().unwrap();
        state.starts += 1;
        if state.fail_start {
            return Err(CoreError::Audio("micrófono falso desconectado".to_string()));
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, CoreError> {
        let state = self.0.lock().unwrap();
        if state.fail_stop {
            return Err(CoreError::Audio("micrófono falso desconectado".to_string()));
        }
        Ok(state.buffer.clone())
    }
}

// ---------------------------------------------------------------------------
// Compuerta

/// Señal que la prueba abre para dejar seguir a un falso que la espera.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn open(&self) {
        let (open, changed) = &*self.0;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }

    /// Espera a que la prueba abra la compuerta, como mucho `TIMEOUT`. Si la prueba
    /// olvida abrirla, falla en lugar de quedarse colgada.
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let guard = open.lock().unwrap();
        let (guard, _) = changed
            .wait_timeout_while(guard, TIMEOUT, |open| !*open)
            .unwrap();
        assert!(*guard, "la prueba no abrió la compuerta a tiempo");
    }
}

// ---------------------------------------------------------------------------
// Motor de voz

struct TranscriberState {
    result: Result<String, CoreError>,
    gate: Option<Gate>,
    calls: Vec<(Language, Option<String>)>,
}

/// Devuelve un texto fijo o un error. Guarda el idioma y el prompt recibidos.
/// Con `gated`, espera a que la prueba abra la compuerta antes de responder.
#[derive(Clone)]
pub struct FakeTranscriber(Arc<Mutex<TranscriberState>>);

impl FakeTranscriber {
    pub fn returning(text: &str) -> Self {
        Self::with_result(Ok(text.to_string()))
    }

    pub fn failing() -> Self {
        Self::with_result(Err(CoreError::Transcription(
            "modelo falso dañado".to_string(),
        )))
    }

    fn with_result(result: Result<String, CoreError>) -> Self {
        Self(Arc::new(Mutex::new(TranscriberState {
            result,
            gate: None,
            calls: Vec::new(),
        })))
    }

    /// Hace que `transcribe` espere a que la prueba abra `gate`.
    pub fn gated(self, gate: &Gate) -> Self {
        self.0.lock().unwrap().gate = Some(gate.clone());
        self
    }

    /// Idioma y prompt de cada llamada a `transcribe`, en orden.
    pub fn calls(&self) -> Vec<(Language, Option<String>)> {
        self.0.lock().unwrap().calls.clone()
    }
}

impl Transcriber for FakeTranscriber {
    fn transcribe(
        &self,
        _audio: &AudioBuffer,
        language: Language,
        initial_prompt: Option<&str>,
    ) -> Result<Transcript, CoreError> {
        let gate = {
            let mut state = self.0.lock().unwrap();
            state
                .calls
                .push((language, initial_prompt.map(str::to_string)));
            state.gate.clone()
        };
        // Espera sin tener el candado, para que la prueba pueda leer `calls`.
        if let Some(gate) = gate {
            gate.wait();
        }
        let state = self.0.lock().unwrap();
        state.result.clone().map(|text| Transcript { text })
    }
}

// ---------------------------------------------------------------------------
// Pegado

#[derive(Default)]
struct InserterState {
    texts: Vec<String>,
    fail: bool,
}

/// Guarda los textos recibidos. Puede fallar.
#[derive(Clone, Default)]
pub struct FakeTextInserter(Arc<Mutex<InserterState>>);

impl FakeTextInserter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn failing() -> Self {
        let fake = Self::default();
        fake.0.lock().unwrap().fail = true;
        fake
    }

    /// Textos recibidos en cada llamada a `insert`, también las que fallaron.
    pub fn texts(&self) -> Vec<String> {
        self.0.lock().unwrap().texts.clone()
    }
}

impl TextInserter for FakeTextInserter {
    fn insert(&self, text: &str) -> Result<(), CoreError> {
        let mut state = self.0.lock().unwrap();
        state.texts.push(text.to_string());
        if state.fail {
            return Err(CoreError::Insertion("ventana falsa cerrada".to_string()));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Atajo

#[derive(Default)]
struct HotkeyState {
    hotkey: Option<Hotkey>,
    callback: Option<HotkeyCallback>,
    fail: bool,
}

/// Guarda el callback para que la prueba dispare `Pressed` y `Released`.
/// Puede fallar al registrar.
#[derive(Clone, Default)]
pub struct FakeHotkeyListener(Arc<Mutex<HotkeyState>>);

impl FakeHotkeyListener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn failing() -> Self {
        let fake = Self::default();
        fake.0.lock().unwrap().fail = true;
        fake
    }

    /// Atajo registrado, si lo hay.
    pub fn hotkey(&self) -> Option<Hotkey> {
        self.0.lock().unwrap().hotkey.clone()
    }

    pub fn press(&self) {
        self.fire(HotkeyEvent::Pressed);
    }

    pub fn release(&self) {
        self.fire(HotkeyEvent::Released);
    }

    /// Llama el callback registrado, como haría el atajo real.
    pub fn fire(&self, event: HotkeyEvent) {
        let state = self.0.lock().unwrap();
        let callback = state
            .callback
            .as_ref()
            .expect("el atajo falso no está registrado");
        callback(event);
    }
}

impl HotkeyListener for FakeHotkeyListener {
    fn register(&mut self, hotkey: Hotkey, on_event: HotkeyCallback) -> Result<(), CoreError> {
        let mut state = self.0.lock().unwrap();
        if state.fail {
            return Err(CoreError::Hotkey("atajo falso ocupado".to_string()));
        }
        state.hotkey = Some(hotkey);
        state.callback = Some(on_event);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Ajustes

/// Devuelve los `Settings` que le da la prueba.
#[derive(Clone, Default)]
pub struct InMemorySettingsRepository(Arc<Mutex<Settings>>);

impl InMemorySettingsRepository {
    pub fn new(settings: Settings) -> Self {
        Self(Arc::new(Mutex::new(settings)))
    }
}

impl SettingsRepository for InMemorySettingsRepository {
    fn load(&self) -> Result<Settings, CoreError> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, settings: &Settings) -> Result<(), CoreError> {
        *self.0.lock().unwrap() = settings.clone();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Historial

/// Guarda las entradas en un `Vec`, en el orden en que llegan.
#[derive(Clone, Default)]
pub struct InMemoryHistoryRepository(Arc<Mutex<Vec<HistoryEntry>>>);

impl InMemoryHistoryRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Textos guardados, del más viejo al más nuevo.
    pub fn texts(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|entry| entry.text.clone())
            .collect()
    }
}

impl HistoryRepository for InMemoryHistoryRepository {
    fn append(&self, entry: HistoryEntry) -> Result<(), CoreError> {
        self.0.lock().unwrap().push(entry);
        Ok(())
    }

    /// Las `limit` entradas más nuevas, de la más nueva a la más vieja.
    fn recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, CoreError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect())
    }
}

// ---------------------------------------------------------------------------
// Observador

/// Envía cada `SessionEvent` a un canal que lee la prueba.
pub struct ChannelObserver(Sender<SessionEvent>);

impl ChannelObserver {
    /// Crea el observador y el extremo del canal que lee la prueba.
    pub fn new() -> (Self, Receiver<SessionEvent>) {
        let (sender, receiver) = mpsc::channel();
        (Self(sender), receiver)
    }
}

impl SessionObserver for ChannelObserver {
    fn notify(&self, event: SessionEvent) {
        // Si la prueba ya soltó el receptor, el evento se descarta.
        let _ = self.0.send(event);
    }
}

/// Siguiente evento de la sesión. Falla si no llega en `TIMEOUT`.
pub fn next_event(events: &Receiver<SessionEvent>) -> SessionEvent {
    events
        .recv_timeout(TIMEOUT)
        .expect("la sesión no envió ningún evento a tiempo")
}
