//! Micrófono de las pruebas de extremo a extremo (ADR 0026).
//!
//! Solo existe con la feature `e2e`, que ningún comando de distribución activa.

use std::path::{Path, PathBuf};

use dicta_core::error::CoreError;
use dicta_core::model::AudioBuffer;
use dicta_core::ports::AudioSource;

/// Audio que «graba» la copia de prueba, dentro de su carpeta de datos.
const AUDIO_FILE: &str = "e2e.wav";

/// Devuelve en `stop` el audio de `{data_dir}/e2e.wav`, como si se hubiera grabado.
pub struct WavAudioSource {
    path: PathBuf,
}

impl WavAudioSource {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(AUDIO_FILE),
        }
    }

    /// Lee un WAV de 16 kHz, mono y 16 bits: el formato del audio fijo de las pruebas.
    fn read(&self) -> Result<AudioBuffer, hound::Error> {
        let mut wav = hound::WavReader::open(&self.path)?;
        let spec = wav.spec();
        if (spec.sample_rate, spec.channels) != (AudioBuffer::SAMPLE_RATE, 1) {
            return Err(hound::Error::FormatError("debe ser de 16 kHz y mono"));
        }
        let samples = wav
            .samples::<i16>()
            .map(|sample| sample.map(|s| f32::from(s) / 32_768.0))
            .collect::<Result<_, _>>()?;
        Ok(AudioBuffer { samples })
    }
}

impl AudioSource for WavAudioSource {
    fn start(&mut self) -> Result<(), CoreError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, CoreError> {
        self.read()
            .map_err(|e| CoreError::Audio(format!("no se pudo leer {}: {e}", self.path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(dir: &Path, sample_rate: u32, samples: &[i16]) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut wav = hound::WavWriter::create(dir.join(AUDIO_FILE), spec).expect("WAV");
        for &sample in samples {
            wav.write_sample(sample).expect("muestra");
        }
        wav.finalize().expect("WAV completo");
    }

    #[test]
    fn rf02_wav_source_returns_the_file_audio() {
        let dir = tempfile::tempdir().expect("carpeta temporal");
        let mut source = WavAudioSource::new(dir.path());

        // Sin el archivo, falla como un micrófono que no responde.
        source.start().expect("inicio");
        assert!(matches!(source.stop(), Err(CoreError::Audio(_))));

        write_wav(dir.path(), 16_000, &[0, 16_384, -32_768]);
        // Cada dictado devuelve el mismo audio.
        for _ in 0..2 {
            source.start().expect("inicio");
            assert_eq!(source.stop().expect("audio").samples, [0.0, 0.5, -1.0]);
        }

        write_wav(dir.path(), 48_000, &[0]);
        assert!(matches!(source.stop(), Err(CoreError::Audio(_))));
    }
}
