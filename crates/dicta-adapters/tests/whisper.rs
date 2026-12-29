//! Pruebas del adaptador de voz a texto (RF-03).

use std::path::{Path, PathBuf};

use dicta_adapters::models::{VAD_MODEL, default_data_dir, models_dir, voice_model};
use dicta_adapters::whisper::{
    Segment, SpeechSpan, WhisperConfig, WhisperTranscriber, cpu_supported, default_threads,
    keep_confident, keep_speech, sampling,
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

/// 0.1 s a 16 kHz: lo que whisper.cpp alarga un tramo y el silencio que pone después.
const GAP: usize = 1_600;

/// Audio en el que cada muestra vale su posición, para saber cuáles quedaron.
fn numbered(len: usize) -> Vec<f32> {
    (0..len).map(|i| i as f32).collect()
}

#[test]
fn rf03_keep_speech_joins_spans_like_whisper_cpp() {
    let samples = numbered(32_000);
    let spans = [
        SpeechSpan {
            start: 1_000,
            end: 5_000,
        },
        SpeechSpan {
            start: 10_000,
            end: 12_000,
        },
        SpeechSpan {
            start: 20_000,
            end: 24_000,
        },
    ];

    let silence = [0.0; GAP];
    let expected = [
        &samples[1_000..5_000 + GAP],
        &silence,
        &samples[10_000..12_000 + GAP],
        &silence,
        // El último tramo no se alarga ni lleva silencio después.
        &samples[20_000..24_000],
    ]
    .concat();
    assert_eq!(keep_speech(&samples, &spans), expected);
}

#[test]
fn rf03_keep_speech_without_spans_is_empty() {
    assert!(keep_speech(&numbered(16_000), &[]).is_empty());
    assert!(keep_speech(&[], &[]).is_empty());
}

#[test]
fn rf03_keep_speech_stays_inside_the_audio() {
    let samples = numbered(10_000);
    let near_the_end = SpeechSpan {
        start: 8_000,
        end: 9_500,
    };
    let past_the_end = SpeechSpan {
        start: 9_000,
        end: 12_000,
    };
    let outside = SpeechSpan {
        start: 11_000,
        end: 12_000,
    };

    // whisper.cpp tampoco incluye la última muestra.
    assert_eq!(
        keep_speech(&samples, &[past_the_end]),
        samples[9_000..9_999]
    );
    // Los 0.1 s que se alarga un tramo también se cortan al final del audio.
    let expected = [&samples[8_000..9_999], &[0.0; GAP]].concat();
    assert_eq!(keep_speech(&samples, &[near_the_end, outside]), expected);
    assert!(keep_speech(&samples, &[outside]).is_empty());
    assert!(keep_speech(&[], &[past_the_end]).is_empty());
}

#[test]
fn rnf06_supported_cpu_loads_the_model_check() {
    // Las PC de desarrollo y los runners de la CI son compatibles.
    assert!(cpu_supported());
    let missing = PathBuf::from("no-existe/ggml-base-q5_1.bin");

    let Err(error) = WhisperTranscriber::new(WhisperConfig {
        model: missing.clone(),
        vad_model: PathBuf::from("no-existe/vad.bin"),
        threads: 1,
    }) else {
        panic!("debía fallar sin el modelo");
    };

    // Pasó la comprobación del procesador y llegó a buscar el modelo.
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

/// Carga el modelo rápido y el VAD de la carpeta de datos.
fn fast_transcriber() -> WhisperTranscriber {
    let models = models_dir(&default_data_dir().expect("carpeta de datos"));
    WhisperTranscriber::new(WhisperConfig {
        model: models.join(voice_model(ModelChoice::Fast).name),
        vad_model: models.join(VAD_MODEL.name),
        threads: default_threads(),
    })
    .expect("modelo cargado")
}

/// 10 s de ruido bajo. Siempre es el mismo: sale de un generador congruencial con una
/// semilla fija.
fn low_noise() -> AudioBuffer {
    let mut seed: u32 = 1;
    let samples = (0..10 * AudioBuffer::SAMPLE_RATE)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed as f32 / u32::MAX as f32 - 0.5) * 0.02
        })
        .collect();
    AudioBuffer { samples }
}

#[test]
#[ignore = "necesita los modelos en default_data_dir()/models/"]
fn rf03_noise_without_voice_returns_empty_text() {
    let transcriber = fast_transcriber();

    for audio in [low_noise(), AudioBuffer { samples: vec![] }] {
        let transcript = transcriber
            .transcribe(&audio, Language::Spanish, None)
            .expect("transcripción");

        assert_eq!(transcript.text, "");
    }
}

#[test]
#[ignore = "necesita los modelos en default_data_dir()/models/"]
fn rf03_transcribes_spanish_fixture() {
    let transcript = fast_transcriber()
        .transcribe(&read_fixture(), Language::Spanish, None)
        .expect("transcripción");

    let text = transcript.text.to_lowercase();
    assert!(
        text.contains("en un lugar de la mancha"),
        "texto transcrito: {text}"
    );
}
