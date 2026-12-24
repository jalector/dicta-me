//! Pruebas del adaptador de micrófono (RF-02) y del nivel de audio (RF-05).

use std::cell::RefCell;
use std::collections::HashSet;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dicta_adapters::audio::{
    CpalAudioSource, LEVEL_CEILING_DB, LEVEL_FLOOR_DB, LevelMeter, LevelMonitor,
    input_device_names, level_from_rms, resample_to_16k, to_mono,
};
use dicta_core::ports::AudioSource;

/// Tono de 440 Hz de `seconds` segundos a `rate` Hz.
fn tone(rate: u32, seconds: f32) -> Vec<f32> {
    let len = (rate as f32 * seconds) as usize;
    (0..len)
        .map(|i| (2.0 * PI * 440.0 * i as f32 / rate as f32).sin() * 0.5)
        .collect()
}

/// RMS de un audio de `db` decibelios.
fn rms_at(db: f32) -> f32 {
    10f32.powf(db / 20.0)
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

#[test]
#[ignore = "necesita un micrófono conectado"]
fn rf02_lists_input_devices_without_repeats() {
    let names = input_device_names().expect("lista de micrófonos");

    assert!(!names.is_empty());
    assert!(names.iter().all(|name| !name.is_empty()), "{names:?}");
    let unique: HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "{names:?}");
}

#[test]
fn rf05_level_is_zero_in_silence() {
    assert_eq!(level_from_rms(0.0), 0.0);
    assert_eq!(level_from_rms(rms_at(LEVEL_FLOOR_DB - 10.0)), 0.0);
    assert!(level_from_rms(rms_at(LEVEL_FLOOR_DB)) < 1e-5);
}

#[test]
fn rf05_level_is_one_at_ceiling_or_above() {
    assert!((level_from_rms(rms_at(LEVEL_CEILING_DB)) - 1.0).abs() < 1e-5);
    assert_eq!(level_from_rms(rms_at(LEVEL_CEILING_DB + 10.0)), 1.0);
    assert_eq!(level_from_rms(1.0), 1.0);
}

#[test]
fn rf05_level_grows_with_volume() {
    let levels: Vec<f32> = [-50.0, -40.0, -30.0, -20.0]
        .into_iter()
        .map(|db| level_from_rms(rms_at(db)))
        .collect();

    assert!(
        levels.windows(2).all(|pair| pair[0] < pair[1]),
        "niveles: {levels:?}"
    );
    // La escala es lineal en decibelios: a medio camino entre el piso y el techo da 0.5.
    let middle = (LEVEL_FLOOR_DB + LEVEL_CEILING_DB) / 2.0;
    assert!((level_from_rms(rms_at(middle)) - 0.5).abs() < 1e-5);
}

#[test]
fn rf05_level_meter_reports_20_levels_per_second() {
    // Tono de amplitud 0.05: cada ventana de 50 ms tiene el mismo RMS.
    let audio: Vec<f32> = tone(48_000, 1.0).iter().map(|s| s * 0.1).collect();
    let levels = RefCell::new(Vec::new());
    let mut meter = LevelMeter::new(48_000);

    // Bloques de tamaño irregular, como los que entrega cpal.
    let mut start = 0;
    for size in [1, 7, 480, 1_000, 333, 2_401, 64].into_iter().cycle() {
        if start == audio.len() {
            break;
        }
        let end = (start + size).min(audio.len());
        meter.push(&audio[start..end], &|level| levels.borrow_mut().push(level));
        start = end;
    }

    let levels = levels.into_inner();
    assert_eq!(levels.len(), 20);
    let expected = level_from_rms(0.05 / 2f32.sqrt());
    assert!(
        levels.iter().all(|level| (level - expected).abs() < 1e-3),
        "niveles: {levels:?}, esperado: {expected}"
    );
}

#[test]
#[ignore = "necesita un micrófono conectado"]
fn rf05_reports_levels_from_default_microphone() {
    let levels = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&levels);
    let mut source = CpalAudioSource::new(None).with_level(Arc::new(move |level: f32| {
        sink.lock().expect("niveles").push(level);
    }));

    source.start().expect("micrófono abierto");
    std::thread::sleep(Duration::from_secs(1));
    source.stop().expect("audio grabado");
    let reported = levels.lock().expect("niveles").clone();

    // El stream tarda unos milisegundos en arrancar: se tolera un 10 %.
    assert!(
        (18..=22).contains(&reported.len()),
        "niveles: {}",
        reported.len()
    );
    assert!(
        reported.iter().all(|level| (0.0..=1.0).contains(level)),
        "niveles: {reported:?}"
    );
    // Con el micrófono cerrado ya no llegan niveles.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(levels.lock().expect("niveles").len(), reported.len());
}

#[test]
#[ignore = "necesita un micrófono conectado"]
fn rf02_level_monitor_reports_levels() {
    let levels = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&levels);
    let monitor = LevelMonitor::start(
        None,
        Arc::new(move |level: f32| sink.lock().expect("niveles").push(level)),
    )
    .expect("micrófono abierto");
    std::thread::sleep(Duration::from_secs(1));
    drop(monitor);
    let reported = levels.lock().expect("niveles").clone();

    // El stream tarda unos milisegundos en arrancar: se tolera un 10 %.
    assert!(
        (18..=22).contains(&reported.len()),
        "niveles: {}",
        reported.len()
    );
    assert!(
        reported.iter().all(|level| (0.0..=1.0).contains(level)),
        "niveles: {reported:?}"
    );
    // Soltarlo cierra el micrófono: ya no llegan niveles.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(levels.lock().expect("niveles").len(), reported.len());
}
