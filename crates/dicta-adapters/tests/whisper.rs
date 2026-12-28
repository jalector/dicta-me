//! Pruebas del adaptador de voz a texto (RF-03).

use std::path::{Path, PathBuf};

use dicta_adapters::models::{VAD_MODEL, default_data_dir, models_dir, voice_model};
use dicta_adapters::whisper::{
    Segment, WhisperConfig, WhisperTranscriber, default_threads, keep_confident, sampling,
};
use dicta_core::error::CoreError;
use dicta_core::model::{AudioBuffer, Language, ModelChoice};
use dicta_core::ports::Transcriber;
use whisper_rs::SamplingStrategy;

fn segment(text: &str, no_speech_prob: f32) -> Segment {
    Segment {
        text: text.to_owned(),
        no_speech_prob,
    }
}

#[test]
fn rf03_drops_segments_without_speech() {
    let segments = [segment(" Hola.", 0.1), segment(" ruido", 0.61)];

    assert_eq!(keep_confident(&segments), "Hola.");
}

#[test]
fn rf03_drops_known_hallucinations() {
    let segments = [
        segment(" Subtítulos realizados por la comunidad de Amara.org", 0.0),
        segment(" ¡Gracias por ver!", 0.0),
        segment("suscríbete al  canal", 0.0),
        segment(" Gracias por ver la casa.", 0.0),
    ];

    assert_eq!(keep_confident(&segments), "Gracias por ver la casa.");
}

#[test]
fn rf03_drops_bracketed_annotations() {
    let segments = [
        segment(" [Música]", 0.0),
        segment(" (risas) ", 0.0),
        segment(" Buenos días.", 0.0),
    ];

    assert_eq!(keep_confident(&segments), "Buenos días.");
}

#[test]
fn rf03_keeps_confident_segments_in_order() {
    let segments = [
        segment(" Primero.", 0.6),
        segment(" Segundo.", 0.2),
        segment(" Tercero.", 0.0),
    ];

    assert_eq!(keep_confident(&segments), "Primero. Segundo. Tercero.");
}

#[test]
fn rf03_returns_empty_text_when_nothing_is_confident() {
    let segments = [segment(" [Música]", 0.0), segment(" algo", 0.9)];

    assert_eq!(keep_confident(&segments), "");
    assert_eq!(keep_confident(&[]), "");
}

#[test]
fn rf03_default_threads_between_1_and_8() {
    let threads = default_threads();

    assert!((1..=8).contains(&threads), "hilos: {threads}");
}

#[test]
fn rnf02_only_the_accurate_model_uses_the_new_parameters() {
    let models = Path::new("models");
    let sampling_of = |choice| sampling(&models.join(voice_model(choice).name));

    assert!(matches!(
        sampling_of(ModelChoice::Accurate),
        SamplingStrategy::BeamSearch { beam_size: 5, .. }
    ));
    assert!(matches!(
        sampling_of(ModelChoice::Fast),
        SamplingStrategy::Greedy { best_of: 1 }
    ));
}

#[test]
fn rf03_fails_when_model_file_is_missing() {
    let missing = PathBuf::from("no-existe/ggml-base-q5_1.bin");
    let config = WhisperConfig {
        model: missing.clone(),
        vad_model: PathBuf::from("no-existe/vad.bin"),
        threads: 1,
    };

    let Err(error) = WhisperTranscriber::new(config) else {
        panic!("debía fallar sin el modelo");
    };

    assert_eq!(
        error,
        CoreError::Transcription(format!("no se encontró el archivo {}", missing.display()))
    );
}

/// Lee el audio fijo: WAV de 16 kHz, mono y 16 bits.
fn read_fixture() -> AudioBuffer {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/quijote-10s.wav");
    let mut reader = hound::WavReader::open(path).expect("audio fijo");
    let samples = reader
        .samples::<i16>()
        .map(|s| f32::from(s.expect("muestra")) / 32_768.0)
        .collect();
    AudioBuffer { samples }
}

#[test]
#[ignore = "necesita los modelos en default_data_dir()/models/"]
fn rf03_transcribes_spanish_fixture() {
    let models = models_dir(&default_data_dir().expect("carpeta de datos"));
    let transcriber = WhisperTranscriber::new(WhisperConfig {
        model: models.join(voice_model(ModelChoice::Fast).name),
        vad_model: models.join(VAD_MODEL.name),
        threads: default_threads(),
    })
    .expect("modelo cargado");

    let transcript = transcriber
        .transcribe(&read_fixture(), Language::Spanish, None)
        .expect("transcripción");

    let text = transcript.text.to_lowercase();
    assert!(
        text.contains("en un lugar de la mancha"),
        "texto transcrito: {text}"
    );
}
