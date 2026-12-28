//! Corpus CHM150 y armado de los audios para medir la precisión (RNF-02, ADR 0027).
//!
//! El archivo se baja a mano con el comando del README y no entra al repositorio.

use std::fs::File;
use std::path::Path;

use dicta_core::model::AudioBuffer;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::{Field, Row};

/// SHA-256 de `train-00000-of-00001.parquet`, en la revisión que fija el README.
pub const CORPUS_SHA256: &str = "f4a516b4bb69050897457428907f5df1c04ad89901aa83340ad68b68c05e7fe5";

/// Duración máxima de un audio armado, con los silencios incluidos. Whisper trabaja
/// con ventanas de 30 s.
const MAX_SAMPLES: usize = 24 * AudioBuffer::SAMPLE_RATE as usize;

/// Silencio entre dos fragmentos: 0.4 s.
const GAP_SAMPLES: usize = AudioBuffer::SAMPLE_RATE as usize * 2 / 5;

/// Un fragmento del corpus, de unos 2 s.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub id: String,
    pub speaker: String,
    pub text: String,
    pub samples: Vec<f32>,
}

/// Fragmentos seguidos de una persona, unidos en un audio parecido a un dictado.
#[derive(Debug, Clone, PartialEq)]
pub struct CorpusAudio {
    /// `audio_id` del primer fragmento.
    pub id: String,
    pub text: String,
    pub audio: AudioBuffer,
}

/// Lee todos los fragmentos del corpus y decodifica su audio FLAC.
pub fn read_clips(path: &Path) -> Result<Vec<Clip>, String> {
    let file = File::open(path).map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
    let reader =
        SerializedFileReader::new(file).map_err(|e| format!("no se pudo leer el corpus: {e}"))?;
    let rows = reader
        .get_row_iter(None)
        .map_err(|e| format!("no se pudo leer el corpus: {e}"))?;
    rows.map(|row| {
        let row = row.map_err(|e| format!("no se pudo leer el corpus: {e}"))?;
        read_clip(row)
    })
    .collect()
}

/// Ordena los fragmentos por `id` y une los seguidos de una misma persona, con 0.4 s
/// de silencio entre ellos, hasta 24 s.
pub fn join_clips(mut clips: Vec<Clip>) -> Vec<CorpusAudio> {
    clips.sort_by(|a, b| a.id.cmp(&b.id));

    let mut audios: Vec<CorpusAudio> = Vec::new();
    let mut last_speaker = None;
    for clip in clips {
        match audios.last_mut() {
            Some(current)
                if last_speaker.as_ref() == Some(&clip.speaker)
                    && current.audio.samples.len() + GAP_SAMPLES + clip.samples.len()
                        <= MAX_SAMPLES =>
            {
                let samples = &mut current.audio.samples;
                samples.resize(samples.len() + GAP_SAMPLES, 0.0);
                samples.extend(clip.samples);
                current.text.push(' ');
                current.text.push_str(&clip.text);
            }
            _ => audios.push(CorpusAudio {
                id: clip.id,
                text: clip.text,
                audio: AudioBuffer {
                    samples: clip.samples,
                },
            }),
        }
        last_speaker = Some(clip.speaker);
    }
    audios
}

/// Toma `limit` elementos repartidos por toda la lista, sin cambiar su orden.
pub fn spread<T>(items: Vec<T>, limit: usize) -> Vec<T> {
    let len = items.len();
    if limit >= len {
        return items;
    }
    let mut picked = (0..limit).map(|i| i * len / limit).peekable();
    items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| picked.next_if_eq(&i).map(|_| item))
        .collect()
}

fn read_clip(row: Row) -> Result<Clip, String> {
    let (mut id, mut speaker, mut text, mut flac) = (None, None, None, None);
    for (name, field) in row.into_columns() {
        match (name.as_str(), field) {
            ("audio_id", Field::Str(value)) => id = Some(value),
            ("speaker_id", Field::Str(value)) => speaker = Some(value),
            ("normalized_text", Field::Str(value)) => text = Some(value),
            ("audio", Field::Group(audio)) => {
                flac = audio
                    .into_columns()
                    .into_iter()
                    .find_map(|(name, field)| match field {
                        Field::Bytes(bytes) if name == "bytes" => Some(bytes),
                        _ => None,
                    });
            }
            _ => {}
        }
    }
    let missing = |column: &str| format!("al corpus le falta la columna «{column}»");
    let id = id.ok_or_else(|| missing("audio_id"))?;
    let flac = flac.ok_or_else(|| missing("audio"))?;
    Ok(Clip {
        speaker: speaker.ok_or_else(|| missing("speaker_id"))?,
        text: text.ok_or_else(|| missing("normalized_text"))?,
        samples: decode_flac(flac.data())
            .map_err(|e| format!("no se pudo decodificar el audio {id}: {e}"))?,
        id,
    })
}

/// Decodifica un FLAC de 16 kHz y mono.
fn decode_flac(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let mut reader = claxon::FlacReader::new(bytes).map_err(|e| e.to_string())?;
    let info = reader.streaminfo();
    if info.sample_rate != AudioBuffer::SAMPLE_RATE || info.channels != 1 {
        return Err(format!(
            "debe ser de 16 kHz y mono; es de {} Hz y {} canales",
            info.sample_rate, info.channels
        ));
    }
    let scale = (1_i64 << (info.bits_per_sample - 1)) as f32;
    reader
        .samples()
        .map(|sample| sample.map(|s| s as f32 / scale))
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())
}
