//! Micrófono con cpal (RF-02) y nivel de audio para la onda de la píldora (RF-05).
//!
//! El micrófono solo está abierto entre `start` y `stop`. El audio vive en memoria
//! y nunca se escribe en disco ni sale del equipo (RNF-03). Del adaptador solo sale
//! el nivel, que es un número. Ver ADR 0013 y ADR 0018.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use dicta_core::error::CoreError;
use dicta_core::model::AudioBuffer;
use dicta_core::ports::AudioSource;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

/// Recibe el nivel de audio, de 0.0 a 1.0. Lo llama el hilo de audio de cpal, así
/// que debe volver rápido.
pub type LevelCallback = Arc<dyn Fn(f32) + Send + Sync>;

/// Este volumen o menos da un nivel de 0.0.
pub const LEVEL_FLOOR_DB: f32 = -55.0;
/// Este volumen o más da un nivel de 1.0.
pub const LEVEL_CEILING_DB: f32 = -15.0;
/// Niveles por segundo mientras graba: una ventana de 50 ms cada uno.
pub const LEVELS_PER_SECOND: u32 = 20;

/// Muestras mono a la frecuencia del micrófono, más el primer error del stream.
#[derive(Default)]
struct Captured {
    samples: Vec<f32>,
    error: Option<String>,
}

/// Micrófono abierto: el hilo dueño del stream y el canal para pararlo.
///
/// `cpal::Stream` no es `Send`, así que vive en un hilo propio que lo abre en `open` y
/// lo cierra en `close` (ADR 0010).
struct OpenMicrophone {
    stop: Sender<()>,
    thread: JoinHandle<()>,
    sample_rate: u32,
}

impl OpenMicrophone {
    /// Vuelve cuando el stream ya está abierto. Sin `sink`, el audio se descarta.
    fn open(
        microphone: Option<String>,
        sink: Option<Arc<Mutex<Captured>>>,
        on_level: Option<LevelCallback>,
    ) -> Result<Self, CoreError> {
        let (stop, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();

        let thread = std::thread::Builder::new()
            .name("dicta-microfono".into())
            .spawn(move || run_stream(microphone, sink, on_level, ready_tx, stop_rx))
            .map_err(|e| {
                CoreError::Audio(format!("no se pudo crear el hilo del micrófono: {e}"))
            })?;

        // Espera a que el stream abra. Si falla, el hilo ya terminó.
        let opened = ready_rx
            .recv()
            .unwrap_or_else(|_| Err("el hilo del micrófono terminó sin abrirlo".into()));
        match opened {
            Ok(sample_rate) => Ok(Self {
                stop,
                thread,
                sample_rate,
            }),
            Err(message) => {
                let _ = thread.join();
                Err(CoreError::Audio(message))
            }
        }
    }

    /// Vuelve cuando el stream ya está cerrado.
    fn close(self) -> Result<(), CoreError> {
        // Cerrar el canal o enviar la señal hace que el hilo suelte el stream.
        let _ = self.stop.send(());
        self.thread
            .join()
            .map_err(|_| CoreError::Audio("el hilo del micrófono falló".into()))
    }
}

/// Grabación en curso.
struct Recording {
    microphone: OpenMicrophone,
    captured: Arc<Mutex<Captured>>,
}

/// Adaptador de `AudioSource` con cpal.
pub struct CpalAudioSource {
    microphone: Option<String>,
    on_level: Option<LevelCallback>,
    recording: Option<Recording>,
}

impl CpalAudioSource {
    /// `microphone` es el nombre exacto del micrófono de los ajustes. Con `None`, o si
    /// no existe, se usa el predeterminado del sistema.
    pub fn new(microphone: Option<String>) -> Self {
        Self {
            microphone,
            on_level: None,
            recording: None,
        }
    }

    /// Avisa el nivel de audio a `on_level` 20 veces por segundo mientras graba
    /// (RF-05). Sin esta llamada, el adaptador no mide el nivel.
    pub fn with_level(mut self, on_level: LevelCallback) -> Self {
        self.on_level = Some(on_level);
        self
    }
}

impl AudioSource for CpalAudioSource {
    fn start(&mut self) -> Result<(), CoreError> {
        if self.recording.is_some() {
            return Err(CoreError::Audio("el micrófono ya está grabando".into()));
        }

        let captured = Arc::new(Mutex::new(Captured::default()));
        let microphone = OpenMicrophone::open(
            self.microphone.clone(),
            Some(Arc::clone(&captured)),
            self.on_level.clone(),
        )?;
        self.recording = Some(Recording {
            microphone,
            captured,
        });
        Ok(())
    }

    fn stop(&mut self) -> Result<AudioBuffer, CoreError> {
        let recording = self
            .recording
            .take()
            .ok_or_else(|| CoreError::Audio("el micrófono no está grabando".into()))?;

        let sample_rate = recording.microphone.sample_rate;
        recording.microphone.close()?;

        let captured = std::mem::take(
            &mut *recording
                .captured
                .lock()
                .map_err(|_| CoreError::Audio("el audio grabado quedó bloqueado".into()))?,
        );
        if let Some(message) = captured.error {
            return Err(CoreError::Audio(message));
        }
        let samples = resample_to_16k(&captured.samples, sample_rate)?;
        Ok(AudioBuffer { samples })
    }
}

/// Mide el nivel del micrófono sin grabar, para la prueba del primer arranque (RF-08).
/// El audio se descarta: no se guarda ni en memoria (RNF-03).
///
/// Soltarlo cierra el micrófono.
pub struct LevelMonitor {
    /// Solo es `None` mientras se suelta.
    microphone: Option<OpenMicrophone>,
}

impl LevelMonitor {
    /// Abre el micrófono y avisa su nivel a `on_level` igual que
    /// [`CpalAudioSource::with_level`]. Elige el micrófono igual que
    /// [`CpalAudioSource::new`].
    pub fn start(microphone: Option<String>, on_level: LevelCallback) -> Result<Self, CoreError> {
        OpenMicrophone::open(microphone, None, Some(on_level)).map(|microphone| Self {
            microphone: Some(microphone),
        })
    }
}

impl Drop for LevelMonitor {
    fn drop(&mut self) {
        if let Some(microphone) = self.microphone.take() {
            // Si el hilo falló, el stream ya se soltó.
            let _ = microphone.close();
        }
    }
}

/// Cuerpo del hilo del micrófono: abre el stream, avisa por `ready` y lo mantiene
/// abierto hasta recibir la señal de `stop`.
fn run_stream(
    microphone: Option<String>,
    sink: Option<Arc<Mutex<Captured>>>,
    on_level: Option<LevelCallback>,
    ready: Sender<Result<u32, String>>,
    stop: Receiver<()>,
) {
    let stream = match open_stream(microphone.as_deref(), sink, on_level) {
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
    sink: Option<Arc<Mutex<Captured>>>,
    on_level: Option<LevelCallback>,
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
        SampleFormat::I8 => build::<i8>(&device, config, sink, on_level),
        SampleFormat::I16 => build::<i16>(&device, config, sink, on_level),
        SampleFormat::I32 => build::<i32>(&device, config, sink, on_level),
        SampleFormat::U8 => build::<u8>(&device, config, sink, on_level),
        SampleFormat::U16 => build::<u16>(&device, config, sink, on_level),
        SampleFormat::F32 => build::<f32>(&device, config, sink, on_level),
        SampleFormat::F64 => build::<f64>(&device, config, sink, on_level),
        other => Err(format!("formato de audio no compatible: {other:?}")),
    }?;
    stream
        .play()
        .map_err(|e| format!("no se pudo empezar a grabar: {e}"))?;
    Ok((stream, sample_rate))
}

/// Nombres de los micrófonos conectados, en el orden del sistema y sin repetir. Son los
/// que acepta `CpalAudioSource::new`: con dos iguales, el adaptador usa el primero.
pub fn input_device_names() -> Result<Vec<String>, CoreError> {
    let devices = cpal::default_host()
        .input_devices()
        .map_err(|e| CoreError::Audio(format!("no se pudo leer la lista de micrófonos: {e}")))?;

    let mut names: Vec<String> = Vec::new();
    // Un micrófono que se desconecta en este momento ya no tiene nombre: se omite.
    for description in devices.filter_map(|device| device.description().ok()) {
        if !names.iter().any(|name| name == description.name()) {
            names.push(description.name().to_string());
        }
    }
    Ok(names)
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
    sink: Option<Arc<Mutex<Captured>>>,
    on_level: Option<LevelCallback>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels;
    let errors = sink.clone();
    let level_on_error = on_level.clone();
    let mut level = on_level.map(|on_level| (LevelMeter::new(config.sample_rate), on_level));
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let floats: Vec<f32> = data.iter().map(|s| f32::from_sample(*s)).collect();
                let mono = to_mono(&floats, channels);
                if let Some(sink) = &sink
                    && let Ok(mut captured) = sink.lock()
                {
                    captured.samples.extend_from_slice(&mono);
                }
                // Fuera del candado, para que el callback del nivel no retrase a `stop`.
                if let Some((meter, on_level)) = level.as_mut() {
                    meter.push(&mono, &**on_level);
                }
            },
            move |error| {
                if let Some(errors) = &errors {
                    if let Ok(mut captured) = errors.lock() {
                        captured
                            .error
                            .get_or_insert_with(|| format!("el micrófono falló: {error}"));
                    }
                } else if let Some(on_level) = &level_on_error
                    // Un salto en el audio no cierra el stream: siguen llegando niveles.
                    && error.kind() != ErrorKind::Xrun
                {
                    // Sin grabación no hay a quién avisar. Si el micrófono se desconecta
                    // ya no llegan niveles: que el medidor no se quede en el último.
                    on_level(0.0);
                }
            },
            None,
        )
        .map_err(|e| format!("no se pudo abrir el micrófono: {e}"))
}

/// Convierte el RMS de una ventana en un nivel de 0.0 a 1.0. Lo pasa a decibelios y
/// lleva de forma lineal `LEVEL_FLOOR_DB` a 0.0 y `LEVEL_CEILING_DB` a 1.0.
pub fn level_from_rms(rms: f32) -> f32 {
    if rms.is_nan() || rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db - LEVEL_FLOOR_DB) / (LEVEL_CEILING_DB - LEVEL_FLOOR_DB)).clamp(0.0, 1.0)
}

/// Mide el nivel del audio mono en ventanas de 50 ms (RF-05).
pub struct LevelMeter {
    window: usize,
    sum_squares: f32,
    count: usize,
}

impl LevelMeter {
    /// `sample_rate` es la frecuencia de las muestras que recibe `push`.
    pub fn new(sample_rate: u32) -> Self {
        Self {
            window: (sample_rate / LEVELS_PER_SECOND).max(1) as usize,
            sum_squares: 0.0,
            count: 0,
        }
    }

    /// Acumula las muestras y llama a `on_level` una vez por cada ventana de 50 ms
    /// completa. Lo que sobra cuenta para la ventana de la siguiente llamada.
    pub fn push(&mut self, mono: &[f32], on_level: &dyn Fn(f32)) {
        for sample in mono {
            self.sum_squares += sample * sample;
            self.count += 1;
            if self.count == self.window {
                let rms = (self.sum_squares / self.count as f32).sqrt();
                on_level(level_from_rms(rms));
                self.sum_squares = 0.0;
                self.count = 0;
            }
        }
    }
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
