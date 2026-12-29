//! Voz a texto con whisper.cpp (RF-03).
//!
//! Solo CPU: whisper-rs se compila sin las features de GPU, y whisper.cpp para
//! cualquier procesador con AVX2 (ADR 0029). El VAD Silero de whisper.cpp quita los
//! silencios antes de transcribir (ADR 0013, ADR 0030).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dicta_core::error::CoreError;
use dicta_core::model::{AudioBuffer, Language, ModelChoice, Transcript};
use dicta_core::ports::Transcriber;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams, WhisperVadParams,
};

use crate::models::voice_model;

/// Rutas de los modelos y número de hilos de whisper.cpp.
#[derive(Debug, Clone)]
pub struct WhisperConfig {
    pub model: PathBuf,
    pub vad_model: PathBuf,
    pub threads: usize,
}

/// Adaptador de `Transcriber` con whisper.cpp.
///
/// Carga los modelos y crea un estado de whisper.cpp una sola vez, en `new`. Cada
/// `transcribe` reutiliza el VAD y ese estado, cada uno detrás de su `Mutex`.
pub struct WhisperTranscriber {
    // El estado guarda su propia referencia al contexto; el contexto se conserva
    // para que viva tanto como el adaptador.
    _context: WhisperContext,
    state: Mutex<WhisperState>,
    vad: Mutex<WhisperVadContext>,
    threads: i32,
    sampling: SamplingStrategy,
}

impl WhisperTranscriber {
    /// Carga el modelo de voz y el del VAD. Cargar no cuenta en la latencia: ocurre
    /// una vez. Falla si el procesador no es compatible, antes de tocar whisper.cpp.
    pub fn new(config: WhisperConfig) -> Result<Self, CoreError> {
        if !cpu_supported() {
            return Err(CoreError::Transcription(UNSUPPORTED_CPU.into()));
        }
        require_file(&config.model)?;
        require_file(&config.vad_model)?;
        let model = path_str(&config.model)?;
        let vad_model = path_str(&config.vad_model)?;

        let context = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|e| {
            CoreError::Transcription(format!("no se pudo cargar el modelo {model}: {e}"))
        })?;
        let state = context.create_state().map_err(|e| {
            CoreError::Transcription(format!("no se pudo preparar el modelo de voz: {e}"))
        })?;
        let mut vad_params = WhisperVadContextParams::default();
        vad_params.set_n_threads(VAD_THREADS);
        let vad = WhisperVadContext::new(vad_model, vad_params).map_err(|e| {
            CoreError::Transcription(format!("no se pudo cargar el modelo {vad_model}: {e}"))
        })?;

        Ok(Self {
            _context: context,
            state: Mutex::new(state),
            vad: Mutex::new(vad),
            threads: i32::try_from(config.threads.max(1)).unwrap_or(1),
            sampling: sampling(&config.model),
        })
    }

    /// Tramos con voz del audio, según el VAD con los parámetros de whisper.cpp.
    fn speech_spans(&self, samples: &[f32]) -> Result<Vec<SpeechSpan>, CoreError> {
        let mut vad = self
            .vad
            .lock()
            .map_err(|_| CoreError::Transcription("el modelo del VAD quedó bloqueado".into()))?;
        let segments = vad
            .segments_from_samples(WhisperVadParams::default(), samples)
            .map_err(|e| CoreError::Transcription(format!("falló la detección de voz: {e}")))?;
        Ok(segments
            .map(|segment| SpeechSpan {
                start: centiseconds_to_samples(segment.start),
                end: centiseconds_to_samples(segment.end),
            })
            .collect())
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(
        &self,
        audio: &AudioBuffer,
        language: Language,
        initial_prompt: Option<&str>,
    ) -> Result<Transcript, CoreError> {
        let speech = keep_speech(&audio.samples, &self.speech_spans(&audio.samples)?);
        if speech.is_empty() {
            // Sin voz, Whisper inventaría un texto.
            return Ok(Transcript {
                text: String::new(),
            });
        }

        let mut params = FullParams::new(self.sampling.clone());
        params.set_n_threads(self.threads);
        params.set_language(Some(language_code(language)));
        params.set_translate(false);
        params.set_no_timestamps(true);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if let Some(prompt) = initial_prompt {
            params.set_initial_prompt(prompt);
        }

        let mut state = self
            .state
            .lock()
            .map_err(|_| CoreError::Transcription("el modelo de voz quedó bloqueado".into()))?;
        state
            .full(params, &speech)
            .map_err(|e| CoreError::Transcription(format!("falló la transcripción: {e}")))?;

        let segments: Vec<Segment> = state
            .as_iter()
            .map(|segment| Segment {
                text: segment
                    .to_str_lossy()
                    .map(|t| t.into_owned())
                    .unwrap_or_default(),
                no_speech_prob: segment.no_speech_probability(),
            })
            .collect();
        Ok(Transcript {
            text: keep_confident(&segments),
        })
    }
}

/// `WhisperTranscriber` compartido entre sesiones (ADR 0022).
///
/// La sesión es dueña de su `Transcriber` y lo suelta al terminar. Cada sesión recibe
/// un clon, así que reiniciarla no vuelve a cargar el modelo.
#[derive(Clone)]
pub struct SharedTranscriber(Arc<WhisperTranscriber>);

impl From<WhisperTranscriber> for SharedTranscriber {
    fn from(transcriber: WhisperTranscriber) -> Self {
        Self(Arc::new(transcriber))
    }
}

impl Transcriber for SharedTranscriber {
    fn transcribe(
        &self,
        audio: &AudioBuffer,
        language: Language,
        initial_prompt: Option<&str>,
    ) -> Result<Transcript, CoreError> {
        self.0.transcribe(audio, language, initial_prompt)
    }
}

/// Detalle del error en un procesador sin las instrucciones de `cpu_supported`.
pub const UNSUPPORTED_CPU: &str =
    "este procesador no es compatible. dicta-me necesita uno con AVX2, FMA, F16C y BMI2";

/// El procesador tiene las instrucciones con las que se compila whisper.cpp: AVX2, FMA,
/// F16C y BMI2 (ADR 0029). En macOS siempre es `true`.
pub fn cpu_supported() -> bool {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
            && std::arch::is_x86_feature_detected!("f16c")
            && std::arch::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        true
    }
}

/// Hilos del VAD. Es un modelo muy pequeño: con 4 hilos tarda el triple (ADR 0030).
const VAD_THREADS: i32 = 1;

/// Tramo con voz, en muestras de 16 kHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechSpan {
    pub start: usize,
    pub end: usize,
}

/// 0.1 s: lo que se alarga cada tramo, menos el último, y el silencio entre dos.
const SPEECH_GAP: usize = AudioBuffer::SAMPLE_RATE as usize / 10;

/// Une los tramos con voz igual que whisper.cpp. Sin tramos, devuelve un audio vacío.
///
/// whisper.cpp solo aplica su VAD en `whisper_full`, y whisper-rs llama a
/// `whisper_full_with_state`. Por eso se repite aquí la unión (ADR 0030).
pub fn keep_speech(samples: &[f32], spans: &[SpeechSpan]) -> Vec<f32> {
    // Como en whisper.cpp, ningún tramo incluye la última muestra.
    let limit = samples.len().saturating_sub(1);
    let mut speech = Vec::with_capacity(samples.len());
    for (i, span) in spans.iter().enumerate() {
        let is_last = i + 1 == spans.len();
        let overlap = if is_last { 0 } else { SPEECH_GAP };
        let start = span.start.min(limit);
        let end = (span.end + overlap).min(limit);
        if start >= end {
            continue;
        }
        speech.extend_from_slice(&samples[start..end]);
        if !is_last {
            speech.resize(speech.len() + SPEECH_GAP, 0.0);
        }
    }
    speech
}

/// El VAD da los tiempos en centésimas de segundo.
fn centiseconds_to_samples(centiseconds: f32) -> usize {
    // Un `as` de `f32` a `usize` satura: un valor negativo queda en 0.
    (centiseconds * (AudioBuffer::SAMPLE_RATE as f32 / 100.0)).round() as usize
}

/// Un segmento de texto de whisper.cpp con su probabilidad de no tener voz.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub text: String,
    pub no_speech_prob: f32,
}

/// Por encima de este valor de `no_speech_prob`, el segmento se descarta.
pub const NO_SPEECH_THRESHOLD: f32 = 0.6;

/// Frases que Whisper inventa en silencio o con ruido. Se comparan normalizadas
/// contra el segmento entero.
pub const HALLUCINATIONS: &[&str] = &[
    "Subtítulos realizados por la comunidad de Amara.org",
    "Subtítulos por la comunidad de Amara.org",
    "Gracias por ver",
    "Gracias por ver el video",
    "Suscríbete",
    "Suscríbete al canal",
];

/// Une, en orden, los segmentos con confianza. Descarta los que superan
/// `NO_SPEECH_THRESHOLD`, las frases de `HALLUCINATIONS` y las anotaciones entre
/// corchetes o paréntesis, como `[Música]`. Sin segmentos, devuelve texto vacío.
pub fn keep_confident(segments: &[Segment]) -> String {
    segments
        .iter()
        .filter(|s| s.no_speech_prob <= NO_SPEECH_THRESHOLD)
        .map(|s| s.text.trim())
        .filter(|t| !t.is_empty() && !is_annotation(t) && !is_hallucination(t))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cómo elige whisper.cpp cada palabra, según el archivo del modelo de voz (ADR 0027).
///
/// El modelo preciso usa beam search: se equivoca menos y tarda un poco más. Cualquier
/// otro usa la búsqueda greedy, que cuida la latencia del rápido (RNF-01).
pub fn sampling(model: &Path) -> SamplingStrategy {
    let accurate = voice_model(ModelChoice::Accurate).name;
    if model.file_name() == Some(OsStr::new(accurate)) {
        SamplingStrategy::BeamSearch {
            beam_size: 5,
            // whisper.cpp no la usa; -1.0 es su valor por defecto.
            patience: -1.0,
        }
    } else {
        SamplingStrategy::Greedy { best_of: 1 }
    }
}

/// Hilos para whisper.cpp: los núcleos disponibles, de 1 a 8. Con más de 8 casi no
/// gana velocidad.
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 8)
}

fn is_annotation(text: &str) -> bool {
    (text.starts_with('[') && text.ends_with(']')) || (text.starts_with('(') && text.ends_with(')'))
}

fn is_hallucination(text: &str) -> bool {
    let normalized = normalize(text);
    HALLUCINATIONS.iter().any(|h| normalize(h) == normalized)
}

/// Minúsculas, solo letras, números y espacios, y espacios repetidos juntados.
fn normalize(text: &str) -> String {
    let kept: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn language_code(language: Language) -> &'static str {
    match language {
        Language::Spanish => "es",
    }
}

fn require_file(path: &Path) -> Result<(), CoreError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(CoreError::Transcription(format!(
            "no se encontró el archivo {}",
            path.display()
        )))
    }
}

fn path_str(path: &Path) -> Result<&str, CoreError> {
    path.to_str()
        .ok_or_else(|| CoreError::Transcription(format!("ruta no válida: {}", path.display())))
}
