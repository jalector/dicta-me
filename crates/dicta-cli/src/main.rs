//! `dicta-cli`: segunda raíz de composición de dicta-me, solo para medir (ADR 0016).
//!
//! - `bench` dicta un WAV fijo varias veces y comprueba la puerta de latencia.
//! - `dictate` graba con el micrófono real y pega en la ventana activa.
//! - `wer` mide el error de palabras del modelo preciso con un corpus (ADR 0027).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use dicta_adapters::audio::CpalAudioSource;
use dicta_adapters::clipboard::system_inserter;
use dicta_adapters::download::has_sha256;
use dicta_adapters::models::{VAD_MODEL, default_data_dir, models_dir, voice_model};
use dicta_adapters::whisper::{WhisperConfig, WhisperTranscriber, default_threads};
use dicta_cli::corpus::{CORPUS_SHA256, CorpusAudio, join_clips, read_clips, spread};
use dicta_cli::wer::{WER_GATE, WerCount, WerRule, count_errors};
use dicta_cli::{
    ChannelObserver, DefaultSettings, FixedAudioSource, HotkeyTrigger, MemoryHistory, NoPaste,
    Phases, RunResult, TimedEvent, contains_expected, format_markdown, format_table, gate_passes,
    median, read_wav_file, run_once, simulated_hotkey,
};
use dicta_core::model::{AudioBuffer, Language, ModelChoice};
use dicta_core::ports::{AudioSource, TextInserter, Transcriber};
use dicta_core::session::{DictationSession, SessionConfig, SessionPorts};

#[derive(Parser)]
#[command(
    name = "dicta-cli",
    version,
    about = "Dicta con los adaptadores reales de dicta-me, y mide la latencia (RNF-01) y la precisión (RNF-02)."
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
    /// Mide el error de palabras del modelo preciso con el corpus CHM150.
    Wer(WerArgs),
}

#[derive(Args)]
struct ModelArgs {
    /// Modelo de voz. Por defecto, el de la carpeta de datos: el preciso en `wer` y el
    /// rápido en los demás comandos.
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

#[derive(Args)]
struct WerArgs {
    /// Archivo .parquet del corpus CHM150. El README dice cómo bajarlo.
    #[arg(long)]
    corpus: PathBuf,
    /// Mide solo esta cantidad de audios, repartidos por el corpus. No aplica la puerta.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    limit: Option<u32>,
    #[command(flatten)]
    models: ModelArgs,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Bench(args) => bench(args),
        Command::Dictate(args) => dictate(args),
        Command::Wer(args) => wer(args),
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

/// Resuelve los modelos y los hilos, y los imprime. Sin `--model`, usa el modelo de
/// `choice` de la carpeta de datos.
fn whisper_config(models: &ModelArgs, choice: ModelChoice) -> Result<WhisperConfig, String> {
    let models_folder = || {
        default_data_dir()
            .map(|dir| models_dir(&dir))
            .ok_or_else(|| {
                "no se encontró la carpeta de datos; usa --model y --vad-model".to_string()
            })
    };
    let model = match &models.model {
        Some(path) => path.clone(),
        None => models_folder()?.join(voice_model(choice).name),
    };
    let vad_model = match &models.vad_model {
        Some(path) => path.clone(),
        None => models_folder()?.join(VAD_MODEL.name),
    };
    let threads = models.threads.unwrap_or_else(default_threads);

    println!("Modelo de voz: {}", model.display());
    println!("Modelo del VAD: {}", vad_model.display());
    println!("Hilos: {threads}");
    Ok(WhisperConfig {
        model,
        vad_model,
        threads,
    })
}

fn start_session(
    models: &ModelArgs,
    audio: Box<dyn AudioSource>,
    inserter: Box<dyn TextInserter>,
) -> Result<Harness, String> {
    let config = whisper_config(models, ModelChoice::Fast)?;
    let loading = Instant::now();
    let transcriber = WhisperTranscriber::new(config).map_err(|e| e.to_string())?;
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
        audio.samples.len() as f64 / f64::from(AudioBuffer::SAMPLE_RATE)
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

/// Audios con más error que imprime `wer`.
const WORST_AUDIOS: usize = 5;

/// Cada cuántos audios avisa `wer` del avance: con el corpus completo tarda minutos.
const PROGRESS_STEP: usize = 25;

fn wer(args: WerArgs) -> Result<ExitCode, String> {
    let is_corpus = has_sha256(&args.corpus, CORPUS_SHA256)
        .map_err(|e| format!("no se pudo leer {}: {e}", args.corpus.display()))?;
    if !is_corpus {
        return Err(format!(
            "el SHA-256 de {} no coincide con el del corpus CHM150; vuelve a bajarlo con el comando del README",
            args.corpus.display()
        ));
    }
    let config = whisper_config(&args.models, ModelChoice::Accurate)?;

    let clips = read_clips(&args.corpus)?;
    let clip_count = clips.len();
    let mut audios = join_clips(clips);
    println!(
        "Corpus: {clip_count} fragmentos unidos en {} audios",
        audios.len()
    );
    if let Some(limit) = args.limit {
        audios = spread(audios, limit as usize);
        println!("Muestra: {} audios (--limit)", audios.len());
    }

    let started = Instant::now();
    let texts = transcribe_all(config, &audios)?;
    println!("Transcripción: {:.0} s\n", started.elapsed().as_secs_f64());

    let count = |rule| -> Vec<WerCount> {
        audios
            .iter()
            .zip(&texts)
            .map(|(audio, text)| count_errors(&audio.text, text, rule))
            .collect()
    };
    let by_audio = count(WerRule::Dictation);
    let dictation: WerCount = by_audio.iter().copied().sum();
    let strict: WerCount = count(WerRule::Strict).into_iter().sum();

    let mut worst: Vec<usize> = (0..audios.len()).collect();
    worst.sort_by(|&a, &b| by_audio[b].rate().total_cmp(&by_audio[a].rate()));
    println!("Audios con más error:");
    for &i in worst.iter().take(WORST_AUDIOS) {
        println!("- {}: {}", audios[i].id, format_wer(by_audio[i]));
        println!("  Referencia: {}", audios[i].text);
        println!("  Resultado:  {}", texts[i]);
    }

    println!();
    println!("Error al dictar (decide RNF-02): {}", format_wer(dictation));
    println!("Error estricto:                  {}", format_wer(strict));

    let limit = WER_GATE * 100.0;
    if args.limit.is_some() {
        println!("Puerta de precisión: no se aplica a una muestra (--limit)");
        Ok(ExitCode::SUCCESS)
    } else if dictation.passes() {
        println!("Puerta de precisión: pasa (límite {limit:.1} %)");
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!("Puerta de precisión: no pasa (límite {limit:.1} %)");
        Ok(ExitCode::FAILURE)
    }
}

fn format_wer(count: WerCount) -> String {
    format!(
        "{:.2} % ({} errores en {} palabras)",
        count.rate() * 100.0,
        count.errors,
        count.words
    )
}

/// Transcribe los audios en orden, con un solo transcriptor.
///
/// whisper.cpp conserva su generador aleatorio entre un audio y el siguiente. Con el
/// mismo orden, dos corridas dan el mismo resultado.
fn transcribe_all(config: WhisperConfig, audios: &[CorpusAudio]) -> Result<Vec<String>, String> {
    let transcriber = WhisperTranscriber::new(config).map_err(|e| e.to_string())?;
    let mut texts = Vec::with_capacity(audios.len());
    for audio in audios {
        let transcript = transcriber
            .transcribe(&audio.audio, Language::Spanish, None)
            .map_err(|e| format!("{}: {e}", audio.id))?;
        texts.push(transcript.text);
        if texts.len().is_multiple_of(PROGRESS_STEP) {
            println!("Transcritos: {} de {}", texts.len(), audios.len());
        }
    }
    Ok(texts)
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
