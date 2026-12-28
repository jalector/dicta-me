//! Voz a texto con whisper.cpp (RF-03).
//!
//! Solo CPU: whisper-rs se compila sin las features de GPU. El VAD Silero de
//! whisper.cpp quita los silencios antes de transcribir (ADR 0013).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dicta_core::error::CoreError;
use dicta_core::model::{AudioBuffer, Language, ModelChoice, Transcript};
use dicta_core::ports::Transcriber;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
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
/// Carga el modelo y crea un estado de whisper.cpp una sola vez, en `new`. Cada
/// `transcribe` reutiliza ese estado detrás de un `Mutex`.
pub struct WhisperTranscriber {
    // El estado guarda su propia referencia al contexto; el contexto se conserva
    // para que viva tanto como el adaptador.
    _context: WhisperContext,
    state: Mutex<WhisperState>,
    vad_model: String,
    threads: i32,
    sampling: SamplingStrategy,
}

impl WhisperTranscriber {
    /// Carga el modelo de voz. Cargar no cuenta en la latencia: ocurre una vez.
    pub fn new(config: WhisperConfig) -> Result<Self, CoreError> {
        require_file(&config.model)?;
        require_file(&config.vad_model)?;
        let model = path_str(&config.model)?;
        let vad_model = path_str(&config.vad_model)?.to_owned();

        let context = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|e| {
            CoreError::Transcription(format!("no se pudo cargar el modelo {model}: {e}"))
        })?;
        let state = context.create_state().map_err(|e| {
            CoreError::Transcription(format!("no se pudo preparar el modelo de voz: {e}"))
        })?;

        Ok(Self {
            _context: context,
            state: Mutex::new(state),
            vad_model,
            threads: i32::try_from(config.threads.max(1)).unwrap_or(1),
            sampling: sampling(&config.model),
        })
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(
        &self,
        audio: &AudioBuffer,
        language: Language,
        initial_prompt: Option<&str>,
    ) -> Result<Transcript, CoreError> {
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
        params.set_vad_model_path(Some(&self.vad_model));
        params.enable_vad(true);

        let mut state = self
            .state
            .lock()
            .map_err(|_| CoreError::Transcription("el modelo de voz quedó bloqueado".into()))?;
        state
            .full(params, &audio.samples)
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
