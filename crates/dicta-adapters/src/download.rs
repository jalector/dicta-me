//! Descarga de los modelos con verificación SHA-256 (RF-08, ADR 0024).
//!
//! Es la única llamada de red de la app (RNF-04). Los bytes van a `{name}.part`, y
//! el archivo toma su nombre final solo después de comprobar su SHA-256. Una descarga
//! cortada o cancelada deja el `.part` en disco, y la siguiente pide solo el resto.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::http::StatusCode;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::models::ModelFile;

/// Sufijo de una descarga a medias.
const PARTIAL_SUFFIX: &str = ".part";

/// Límite para resolver el nombre del servidor, y otro igual para conectar.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Tiempo sin recibir datos que cuenta como un corte. También es lo más que tarda en
/// notarse una cancelación con la red colgada.
const READ_TIMEOUT: Duration = Duration::from_secs(20);

/// Bytes de cada lectura, de la red y del disco.
const BUFFER_SIZE: usize = 64 * 1024;

/// Motivo por el que una descarga no terminó. El detalle es para stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// Falló la conexión, o se cortó. El `.part` se conserva.
    Network(String),
    /// No se pudo leer o escribir en la carpeta de modelos.
    Storage(String),
    /// El archivo completo no tiene el SHA-256 esperado. El `.part` se borra.
    Checksum,
    /// La persona la canceló. El `.part` se conserva.
    Cancelled,
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(detail) => write!(f, "Error de red: {detail}"),
            Self::Storage(detail) => write!(f, "Error al guardar el modelo: {detail}"),
            Self::Checksum => write!(f, "El archivo no tiene el SHA-256 esperado"),
            Self::Cancelled => write!(f, "Descarga cancelada"),
        }
    }
}

impl std::error::Error for DownloadError {}

/// Descarga `file` en la carpeta `models`, o retoma la descarga que quedó a medias.
///
/// `on_progress` recibe los bytes del archivo que ya están en disco, después de cada
/// escritura. Bloquea hasta terminar, así que corre en su propio hilo.
pub fn download(
    file: &ModelFile,
    models: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64),
) -> Result<(), DownloadError> {
    fs::create_dir_all(models).map_err(|e| storage_error(models, &e))?;

    let part = partial_path(models, file);
    let start = partial_size(models, file);
    // Si el `.part` ya está completo, solo falta comprobarlo.
    if start < file.size {
        match fetch(file, &part, start, cancel, on_progress) {
            // Con la red colgada, la cancelación se nota cuando vence el límite.
            Err(DownloadError::Network(_)) if cancel.load(Ordering::Relaxed) => {
                return Err(DownloadError::Cancelled);
            }
            result => result?,
        }
    }

    if !has_sha256(&part, file.sha256).map_err(|e| storage_error(&part, &e))? {
        fs::remove_file(&part).map_err(|e| storage_error(&part, &e))?;
        return Err(DownloadError::Checksum);
    }
    let target = models.join(file.name);
    fs::rename(&part, &target).map_err(|e| storage_error(&target, &e))
}

/// Bytes que se pueden aprovechar de una descarga a medias; 0 si no hay ninguna.
///
/// Un `.part` más grande que el archivo no sirve, y también cuenta como 0.
pub fn partial_size(models: &Path, file: &ModelFile) -> u64 {
    fs::metadata(partial_path(models, file))
        .map(|metadata| metadata.len())
        .ok()
        .filter(|size| *size <= file.size)
        .unwrap_or(0)
}

/// Compara el SHA-256 del archivo ya descargado con el esperado.
pub fn verify(models: &Path, file: &ModelFile) -> io::Result<bool> {
    has_sha256(&models.join(file.name), file.sha256)
}

/// Pide el archivo desde el byte `start` y lo escribe en `part` hasta completarlo.
fn fetch(
    file: &ModelFile,
    part: &Path,
    start: u64,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64),
) -> Result<(), DownloadError> {
    let mut request = agent().get(file.url);
    if start > 0 {
        request = request.header("Range", format!("bytes={start}-"));
    }
    let response = request.call().map_err(network_error)?;

    // Solo un 206 trae el resto. Con cualquier otra respuesta válida, el servidor
    // ignoró `Range` y manda el archivo desde el principio.
    let resumes = start > 0 && response.status() == StatusCode::PARTIAL_CONTENT;
    let mut written = if resumes { start } else { 0 };
    let mut output = if resumes {
        OpenOptions::new().append(true).open(part)
    } else {
        File::create(part)
    }
    .map_err(|e| storage_error(part, &e))?;

    // `take` descarta lo que el servidor mande de más.
    let mut body = response.into_body().into_reader().take(file.size - written);
    let mut buffer = vec![0; BUFFER_SIZE];
    while written < file.size {
        let read = body.read(&mut buffer).map_err(network_error)?;
        if read == 0 {
            return Err(DownloadError::Network(format!(
                "la descarga terminó en {written} de {} bytes",
                file.size
            )));
        }
        output
            .write_all(&buffer[..read])
            .map_err(|e| storage_error(part, &e))?;
        written += read as u64;
        on_progress(written);

        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
    }
    Ok(())
}

/// Cliente HTTP con el TLS y los certificados del sistema. No hay un límite para la
/// descarga completa: con una conexión lenta, el modelo preciso tarda varios minutos.
fn agent() -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .build()
        .new_agent()
}

/// Compara el SHA-256 de cualquier archivo con `expected`, en hexadecimal y minúsculas.
pub fn has_sha256(path: &Path, expected: &str) -> io::Result<bool> {
    let mut input = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; BUFFER_SIZE];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(actual == expected)
}

fn partial_path(models: &Path, file: &ModelFile) -> PathBuf {
    models.join(format!("{}{PARTIAL_SUFFIX}", file.name))
}

fn network_error(error: impl fmt::Display) -> DownloadError {
    DownloadError::Network(error.to_string())
}

fn storage_error(path: &Path, error: &io::Error) -> DownloadError {
    DownloadError::Storage(format!("no se pudo usar {}: {error}", path.display()))
}
