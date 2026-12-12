//! Micrófono con cpal (RF-02).
//!
//! El micrófono solo está abierto entre `start` y `stop`. El audio vive en memoria
//! y nunca se escribe en disco ni sale del equipo (RNF-03). Ver ADR 0013.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use dicta_core::error::CoreError;
use dicta_core::model::AudioBuffer;
use dicta_core::ports::AudioSource;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

/// Muestras mono a la frecuencia del micrófono, más el primer error del stream.
#[derive(Default)]
struct Captured {
    samples: Vec<f32>,
    error: Option<String>,
}

/// Grabación en curso: el hilo dueño del stream y el canal para pararlo.
struct Recording {
    stop: Sender<()>,
    thread: JoinHandle<()>,
    captured: Arc<Mutex<Captured>>,
    sample_rate: u32,
}

/// Adaptador de `AudioSource` con cpal.
///
/// `cpal::Stream` no es `Send`, así que vive en un hilo propio que lo abre en
/// `start` y lo cierra en `stop` (ADR 0010).
pub struct CpalAudioSource {
    microphone: Option<String>,
    recording: Option<Recording>,
}

impl CpalAudioSource {
    /// `microphone` es el nombre exacto del micrófono de los ajustes. Con `None`, o si
    /// no existe, se usa el predeterminado del sistema.
    pub fn new(microphone: Option<String>) -> Self {
        Self {
            microphone,
            recording: None,
        }
    }
}

impl AudioSource for CpalAudioSource {
    fn start(&mut self) -> Result<(), CoreError> {
        if self.recording.is_some() {
            return Err(CoreError::Audio("el micrófono ya está grabando".into()));
        }

        let captured = Arc::new(Mutex::new(Captured::default()));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let microphone = self.microphone.clone();
        let sink = Arc::clone(&captured);

        let thread = std::thread::Builder::new()
            .name("dicta-microfono".into())
            .spawn(move || record(microphone, sink, ready_tx, stop_rx))
            .map_err(|e| {
                CoreError::Audio(format!("no se pudo crear el hilo del micrófono: {e}"))
            })?;

        // Espera a que el stream abra. Si falla, el hilo ya terminó.
        let opened = ready_rx
            .recv()
            .unwrap_or_else(|_| Err("el hilo del micrófono terminó sin abrirlo".into()));
        match opened {
            Ok(sample_rate) => {
                self.recording = Some(Recording {
                    stop: stop_tx,
                    thread,
                    captured,
                    sample_rate,
                });
                Ok(())
            }
            Err(message) => {
                let _ = thread.join();
                Err(CoreError::Audio(message))
            }
        }
    }

    fn stop(&mut self) -> Result<AudioBuffer, CoreError> {
        let recording = self
            .recording
            .take()
            .ok_or_else(|| CoreError::Audio("el micrófono no está grabando".into()))?;

        // Cerrar el canal o enviar la señal hace que el hilo suelte el stream.
        let _ = recording.stop.send(());
        recording
            .thread
            .join()
            .map_err(|_| CoreError::Audio("el hilo del micrófono falló".into()))?;

        let captured = std::mem::take(
            &mut *recording
                .captured
                .lock()
                .map_err(|_| CoreError::Audio("el audio grabado quedó bloqueado".into()))?,
        );
        if let Some(message) = captured.error {
            return Err(CoreError::Audio(message));
        }
        let samples = resample_to_16k(&captured.samples, recording.sample_rate)?;
        Ok(AudioBuffer { samples })
    }
}

/// Cuerpo del hilo del micrófono: abre el stream, avisa por `ready` y lo mantiene
/// abierto hasta recibir la señal de `stop`.
fn record(
    microphone: Option<String>,
    sink: Arc<Mutex<Captured>>,
    ready: Sender<Result<u32, String>>,
    stop: Receiver<()>,
) {
    let stream = match open_stream(microphone.as_deref(), sink) {
        Ok((stream, sample_rate)) => {
            let _ = ready.send(Ok(sample_rate));
            stream
        }
        Err(message) => {
            let _ = ready.send(Err(message));
            return;
        }
    };
    // Bloquea hasta `stop` o hasta que se suelte el emisor.
    let _ = stop.recv();
    drop(stream);
}

fn open_stream(
    microphone: Option<&str>,
    sink: Arc<Mutex<Captured>>,
) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = find_device(&host, microphone)
        .ok_or_else(|| "no hay ningún micrófono disponible".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("no se pudo leer la configuración del micrófono: {e}"))?;
    let format = supported.sample_format();
    let config = supported.config();
    let sample_rate = config.sample_rate;

    let stream = match format {
        SampleFormat::I8 => build::<i8>(&device, config, sink),
        SampleFormat::I16 => build::<i16>(&device, config, sink),
        SampleFormat::I32 => build::<i32>(&device, config, sink),
        SampleFormat::U8 => build::<u8>(&device, config, sink),
        SampleFormat::U16 => build::<u16>(&device, config, sink),
        SampleFormat::F32 => build::<f32>(&device, config, sink),
        SampleFormat::F64 => build::<f64>(&device, config, sink),
        other => Err(format!("formato de audio no compatible: {other:?}")),
    }?;
    stream
        .play()
        .map_err(|e| format!("no se pudo empezar a grabar: {e}"))?;
    Ok((stream, sample_rate))
}

/// Busca el micrófono por nombre exacto. Si no lo encuentra, usa el predeterminado.
fn find_device(host: &cpal::Host, microphone: Option<&str>) -> Option<cpal::Device> {
    if let Some(name) = microphone {
        let found = host.input_devices().ok().and_then(|mut devices| {
            devices.find(|d| d.description().is_ok_and(|desc| desc.name() == name))
        });
        if found.is_some() {
            return found;
        }
    }
    host.default_input_device()
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    sink: Arc<Mutex<Captured>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels;
    let errors = Arc::clone(&sink);
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let floats: Vec<f32> = data.iter().map(|s| f32::from_sample(*s)).collect();
                if let Ok(mut captured) = sink.lock() {
                    captured.samples.extend(to_mono(&floats, channels));
                }
            },
            move |error| {
                if let Ok(mut captured) = errors.lock() {
                    captured
                        .error
                        .get_or_insert_with(|| format!("el micrófono falló: {error}"));
                }
            },
            None,
        )
        .map_err(|e| format!("no se pudo abrir el micrófono: {e}"))
}

/// Mezcla audio intercalado a mono promediando los canales.
pub fn to_mono(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let channels = usize::from(channels.max(1));
    if channels == 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Remuestrea audio mono a 16 kHz con el resampler FFT de rubato, que filtra el
/// aliasing. A 16 kHz devuelve el audio sin cambios.
pub fn resample_to_16k(samples: &[f32], from_rate: u32) -> Result<Vec<f32>, CoreError> {
    let target = AudioBuffer::SAMPLE_RATE;
    if from_rate == target || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    let error =
        |e: &dyn std::fmt::Display| CoreError::Audio(format!("no se pudo remuestrear: {e}"));

    let mut resampler = Fft::<f32>::new(
        from_rate as usize,
        target as usize,
        1024,
        1,
        FixedSync::Input,
    )
    .map_err(|e| error(&e))?;
    let input = InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| error(&e))?;
    let output = resampler
        .process_all(&input, samples.len(), None)
        .map_err(|e| error(&e))?;
    Ok(output.take_data())
}
