//! `dicta-cli`: segunda raíz de composición de dicta-me, solo para medir (ADR 0016).
//!
//! - `bench` dicta un WAV fijo varias veces y comprueba la puerta de latencia.
//! - `dictate` graba con el micrófono real y pega en la ventana activa.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use dicta_adapters::audio::CpalAudioSource;
use dicta_adapters::clipboard::system_inserter;
use dicta_adapters::models::{VAD_MODEL, default_data_dir, models_dir, voice_model};
use dicta_adapters::whisper::{WhisperConfig, WhisperTranscriber, default_threads};
use dicta_cli::{
    ChannelObserver, DefaultSettings, FixedAudioSource, HotkeyTrigger, MemoryHistory, NoPaste,
    Phases, RunResult, TimedEvent, contains_expected, format_markdown, format_table, gate_passes,
    median, read_wav_file, run_once, simulated_hotkey,
};
use dicta_core::model::ModelChoice;
use dicta_core::ports::{AudioSource, TextInserter};
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};

#[derive(Parser)]
#[command(
    name = "dicta-cli",
    version,
    about = "Dicta con los adaptadores reales de dicta-me y mide la latencia (RNF-01)."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Dicta un WAV fijo varias veces y comprueba la puerta de latencia.
    Bench(BenchArgs),
    /// Graba con el micrófono y pega el texto en la ventana activa.
    Dictate(DictateArgs),
}

#[derive(Args)]
struct ModelArgs {
    /// Modelo de voz. Por defecto, el modelo rápido de la carpeta de datos.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Modelo del VAD. Por defecto, el de la carpeta de datos.
    #[arg(long = "vad-model")]
    vad_model: Option<PathBuf>,
    /// Hilos de whisper.cpp. Por defecto, los núcleos disponibles, de 1 a 8.
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args)]
struct BenchArgs {
    /// WAV de 16 kHz y mono.
    #[arg(long)]
    audio: PathBuf,
    /// Corridas que cuentan, después de una de calentamiento.
    #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..))]
    runs: u32,
    #[command(flatten)]
    models: ModelArgs,
    /// Frase que debe aparecer en el texto, sin distinguir mayúsculas ni signos.
    #[arg(long)]
    expect: Option<String>,
    /// No pega: mide en local sin escribir en la terminal.
    #[arg(long = "no-paste")]
    no_paste: bool,
    /// Archivo al que se agrega la tabla en Markdown, como `$GITHUB_STEP_SUMMARY`.
    #[arg(long)]
    summary: Option<PathBuf>,
}

#[derive(Args)]
struct DictateArgs {
    /// Segundos que graba.
    #[arg(long, default_value_t = 10)]
    seconds: u64,
    /// Segundos de cuenta regresiva para cambiar a la ventana de destino.
    #[arg(long, default_value_t = 3)]
    countdown: u64,
    #[command(flatten)]
    models: ModelArgs,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Bench(args) => bench(args),
        Command::Dictate(args) => dictate(args),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("dicta-cli: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Sesión en marcha con su atajo simulado y sus eventos.
struct Harness {
    // Se suelta al final, después de las corridas.
    _session: DictationSession,
    trigger: HotkeyTrigger,
    events: mpsc::Receiver<TimedEvent>,
}

fn start_session(
    models: &ModelArgs,
    audio: Box<dyn AudioSource>,
    inserter: Box<dyn TextInserter>,
) -> Result<Harness, String> {
    let models_folder = || {
        default_data_dir()
            .map(|dir| models_dir(&dir))
            .ok_or_else(|| {
                "no se encontró la carpeta de datos; usa --model y --vad-model".to_string()
            })
    };
    let model = match &models.model {
        Some(path) => path.clone(),
        None => models_folder()?.join(voice_model(ModelChoice::Fast).name),
    };
    let vad_model = match &models.vad_model {
        Some(path) => path.clone(),
        None => models_folder()?.join(VAD_MODEL.name),
    };
    let threads = models.threads.unwrap_or_else(default_threads);

    println!("Modelo de voz: {}", model.display());
    println!("Modelo del VAD: {}", vad_model.display());
    println!("Hilos: {threads}");
    let loading = Instant::now();
    let transcriber = WhisperTranscriber::new(WhisperConfig {
        model,
        vad_model,
        threads,
    })
    .map_err(|e| e.to_string())?;
    println!("Modelo cargado en {:.2} s", loading.elapsed().as_secs_f64());

    let (hotkeys, trigger) = simulated_hotkey();
    let (events_tx, events) = mpsc::channel();
    let session = DictationSession::start(
        SessionPorts {
            audio,
            transcriber: Box::new(transcriber),
            inserter,
            hotkeys: Box::new(hotkeys),
            settings: Box::new(DefaultSettings),
            history: Box::new(MemoryHistory::default()),
            observer: Box::new(ChannelObserver::new(events_tx)),
        },
        SessionConfig::default(),
    )
    .map_err(|e| format!("no se pudo iniciar la sesión: {e}"))?;

    Ok(Harness {
        _session: session,
        trigger,
        events,
    })
}

fn bench(args: BenchArgs) -> Result<ExitCode, String> {
    let audio = read_wav_file(&args.audio)?;
    println!(
        "Audio: {} ({:.2} s)",
        args.audio.display(),
        audio.samples.len() as f64 / f64::from(dicta_core::model::AudioBuffer::SAMPLE_RATE)
    );
    let inserter: Box<dyn TextInserter> = if args.no_paste {
        println!("Pegado: desactivado (--no-paste)");
        Box::new(NoPaste)
    } else {
        Box::new(system_inserter())
    };
    let harness = start_session(
        &args.models,
        Box::new(FixedAudioSource::new(audio)),
        inserter,
    )?;

    let mut failures = Vec::new();
    match run_once(&harness.trigger, &harness.events, Duration::ZERO) {
        Ok(run) => println!(
            "Calentamiento: {:.2} s (no cuenta)",
            run.phases.total().as_secs_f64()
        ),
        Err(failure) => failures.push(format!("calentamiento: {failure}")),
    }

    let mut runs: Vec<Phases> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    for i in 1..=args.runs {
        match run_once(&harness.trigger, &harness.events, Duration::ZERO) {
            Ok(RunResult { phases, text }) => {
                runs.push(phases);
                texts.push(text);
            }
            Err(failure) => failures.push(format!("corrida {i}: {failure}")),
        }
    }

    let totals: Vec<Duration> = runs.iter().map(Phases::total).collect();
    let median_total = median(&totals);
    let text = texts.last().cloned().unwrap_or_default();

    if runs.len() < args.runs as usize {
        failures.push(format!(
            "solo terminaron en reposo {} de {} corridas",
            runs.len(),
            args.runs
        ));
    }
    if !runs.is_empty() && !gate_passes(median_total) {
        failures.push(format!(
            "la mediana, {:.2} s, pasa de 3.00 s",
            median_total.as_secs_f64()
        ));
    }
    if texts.iter().any(|t| t.trim().is_empty()) || texts.is_empty() {
        failures.push("el texto transcrito quedó vacío".into());
    }
    if let Some(expected) = &args.expect
        && let Some(missing) = texts.iter().find(|t| !contains_expected(t, expected))
    {
        failures.push(format!("el texto no contiene «{expected}»: {missing}"));
    }

    let passed = failures.is_empty();
    println!();
    print!("{}", format_table(&runs));
    println!("Texto transcrito: {text}");
    if let Some(summary) = &args.summary {
        append_summary(summary, &format_markdown(&runs, &text, passed))?;
    }

    if passed {
        println!(
            "Puerta de latencia: pasa (mediana {:.2} s, límite 3.00 s)",
            median_total.as_secs_f64()
        );
        Ok(ExitCode::SUCCESS)
    } else {
        for failure in &failures {
            eprintln!("dicta-cli: {failure}");
        }
        eprintln!("Puerta de latencia: no pasa");
        Ok(ExitCode::FAILURE)
    }
}

fn dictate(args: DictateArgs) -> Result<ExitCode, String> {
    let harness = start_session(
        &args.models,
        Box::new(CpalAudioSource::new(None)),
        Box::new(system_inserter()),
    )?;

    println!("Cambia a la ventana donde quieres el texto.");
    for remaining in (1..=args.countdown).rev() {
        println!("Grabando en {remaining}…");
        std::thread::sleep(Duration::from_secs(1));
    }
    println!("Grabando {} s. Habla ahora.", args.seconds);

    let run = run_once(
        &harness.trigger,
        &harness.events,
        Duration::from_secs(args.seconds),
    )
    .map_err(|failure| failure.to_string())?;

    println!();
    print!("{}", format_table(&[run.phases]));
    println!("Texto pegado: {}", run.text);
    Ok(ExitCode::SUCCESS)
}

/// Agrega el informe al final del archivo de resumen, sin borrar lo que tenía.
fn append_summary(path: &Path, markdown: &str) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
    writeln!(file, "{markdown}").map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))
}
