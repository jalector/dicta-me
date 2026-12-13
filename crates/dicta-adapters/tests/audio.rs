//! Pruebas del adaptador de micrófono (RF-02).

use std::f32::consts::PI;
use std::time::Duration;

use dicta_adapters::audio::{CpalAudioSource, resample_to_16k, to_mono};
use dicta_core::ports::AudioSource;

/// Tono de 440 Hz de `seconds` segundos a `rate` Hz.
fn tone(rate: u32, seconds: f32) -> Vec<f32> {
    let len = (rate as f32 * seconds) as usize;
    (0..len)
        .map(|i| (2.0 * PI * 440.0 * i as f32 / rate as f32).sin() * 0.5)
        .collect()
}

fn assert_len_close(actual: usize, expected: usize) {
    let tolerance = expected / 100;
    assert!(
        actual.abs_diff(expected) <= tolerance,
        "muestras: {actual}, esperadas: {expected} ± {tolerance}"
    );
}

#[test]
fn rf02_mixes_stereo_to_mono() {
    let stereo = [1.0, 0.0, 0.5, 0.5, -1.0, 1.0];

    assert_eq!(to_mono(&stereo, 2), vec![0.5, 0.5, 0.0]);
    assert_eq!(to_mono(&[0.1, 0.2], 1), vec![0.1, 0.2]);
}

#[test]
fn rf02_resamples_48k_to_16k() {
    let output = resample_to_16k(&tone(48_000, 1.0), 48_000).expect("remuestreo");

    assert_len_close(output.len(), 16_000);
}

#[test]
fn rf02_resamples_44_1k_to_16k() {
    let output = resample_to_16k(&tone(44_100, 1.0), 44_100).expect("remuestreo");

    assert_len_close(output.len(), 16_000);
}

#[test]
fn rf02_keeps_16k_audio_unchanged() {
    let input = tone(16_000, 0.5);

    let output = resample_to_16k(&input, 16_000).expect("remuestreo");

    assert_eq!(output, input);
}

#[test]
#[ignore = "necesita un micrófono conectado"]
fn rf02_records_from_default_microphone() {
    let mut source = CpalAudioSource::new(None);

    source.start().expect("micrófono abierto");
    std::thread::sleep(Duration::from_secs(1));
    let audio = source.stop().expect("audio grabado");

    // El stream tarda unos milisegundos en arrancar: se tolera un 10 %.
    assert!(
        audio.samples.len().abs_diff(16_000) <= 1_600,
        "muestras: {}",
        audio.samples.len()
    );
}
