//! Pruebas de la lógica de medición de `dicta-cli` (RNF-01).

use std::io::Cursor;
use std::path::Path;
use std::time::{Duration, Instant};

use dicta_cli::{
    Phases, RunFailure, TimedState, contains_expected, gate_passes, median, read_wav,
    read_wav_file, split_phases,
};
use dicta_core::state::{SessionError, SessionState};

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn rnf01_median_of_odd_and_even_runs() {
    assert_eq!(median(&[ms(300), ms(100), ms(200)]), ms(200));
    assert_eq!(median(&[ms(400), ms(100), ms(300), ms(200)]), ms(250));
    assert_eq!(median(&[ms(700)]), ms(700));
    assert_eq!(median(&[]), Duration::ZERO);
}

#[test]
fn rnf01_gate_passes_at_exactly_three_seconds() {
    assert!(gate_passes(Duration::from_secs(3)));
    assert!(gate_passes(ms(1_250)));
}

#[test]
fn rnf01_gate_fails_above_three_seconds() {
    assert!(!gate_passes(ms(3_001)));
}

fn at(start: Instant, millis: u64, state: SessionState) -> TimedState {
    TimedState {
        state,
        at: start + ms(millis),
    }
}

#[test]
fn rnf01_splits_latency_into_phases() {
    let released = Instant::now();
    let states = [
        at(released, 10, SessionState::Transcribing),
        at(released, 910, SessionState::Inserting),
        at(released, 1_200, SessionState::Idle),
    ];

    let phases = split_phases(released, &states).expect("fases");

    assert_eq!(
        phases,
        Phases {
            stop: ms(10),
            transcribe: ms(900),
            paste: ms(290),
        }
    );
    assert_eq!(phases.total(), ms(1_200));
}

#[test]
fn rnf01_run_with_error_or_without_idle_fails() {
    let released = Instant::now();
    let with_error = [
        at(released, 10, SessionState::Transcribing),
        at(released, 500, SessionState::Error(SessionError::NoSpeech)),
        at(released, 501, SessionState::Idle),
    ];
    let without_idle = [
        at(released, 10, SessionState::Transcribing),
        at(released, 500, SessionState::Inserting),
    ];

    assert_eq!(
        split_phases(released, &with_error),
        Err(RunFailure::Session(SessionError::NoSpeech))
    );
    assert!(split_phases(released, &without_idle).is_err());
}

#[test]
fn rnf01_expect_ignores_case_and_punctuation() {
    let text = "En un lugar de la Mancha, de cuyo nombre no quiero acordarme.";

    assert!(contains_expected(text, "en un lugar de la mancha"));
    assert!(contains_expected(text, "¡MANCHA de cuyo!"));
    assert!(!contains_expected(text, "en el lugar de la mancha"));
}

/// WAV en memoria con el formato pedido. Nunca toca el disco.
fn wav_bytes(sample_rate: u32, channels: u16, frames: usize) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut cursor, spec).unwrap();
    for i in 0..frames * usize::from(channels) {
        writer.write_sample((i % 100) as i16).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}

#[test]
fn rnf01_reads_16k_mono_wav() {
    let audio = read_wav(Cursor::new(wav_bytes(16_000, 1, 1_600))).expect("WAV válido");
    assert_eq!(audio.samples.len(), 1_600);

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dicta-adapters/tests/fixtures/quijote-10s.wav");
    let audio = read_wav_file(&fixture).expect("audio fijo");
    assert_eq!(audio.samples.len(), 160_000);
}

#[test]
fn rnf01_rejects_wav_that_is_not_16k_mono() {
    let stereo = read_wav(Cursor::new(wav_bytes(16_000, 2, 100)));
    let at_48k = read_wav(Cursor::new(wav_bytes(48_000, 1, 100)));

    assert!(stereo.unwrap_err().contains("16 kHz y mono"));
    assert!(at_48k.unwrap_err().contains("16 kHz y mono"));
}
