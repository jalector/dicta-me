//! Pruebas de la descarga de modelos (RF-08), con un servidor HTTP local.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use dicta_adapters::download::{DownloadError, download, partial_size, verify};
use dicta_adapters::models::{ModelFile, VAD_MODEL, is_installed};

const NAME: &str = "modelo.bin";
const PART: &str = "modelo.bin.part";
const SIZE: usize = 200_000;
/// Bytes que ya están en disco en las pruebas que retoman una descarga.
const PARTIAL: usize = 80_000;
/// SHA-256 de `content()`, calculado con otra herramienta.
const CONTENT_SHA256: &str = "e24bc62381f1224fbbb74688663f8f9743b9680b193edd666835e97b06e730eb";

fn content() -> Vec<u8> {
    (0..SIZE).map(|i| (i % 251) as u8).collect()
}

fn model(url: String) -> ModelFile {
    ModelFile {
        name: NAME,
        url: url.leak(),
        size: SIZE as u64,
        sha256: CONTENT_SHA256,
    }
}

/// Atiende una sola petición con esa respuesta y cierra la conexión. El hilo devuelve
/// las cabeceras de la petición, en minúsculas.
fn serve(status: &str, content_length: usize, body: Vec<u8>) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("puerto libre");
    let url = format!(
        "http://{}/{NAME}",
        listener.local_addr().expect("dirección")
    );
    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {content_length}\r\n\r\n");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("conexión");
        let request = BufReader::new(&stream)
            .lines()
            .map(|line| line.expect("cabecera"))
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        // El cliente puede cerrar antes, por ejemplo al cancelar.
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&body));
        request.to_lowercase()
    });
    (url, server)
}

/// Dirección en la que nadie responde.
fn closed_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("puerto libre");
    format!("http://{}/", listener.local_addr().expect("dirección"))
}

/// Descarga sin cancelar. Devuelve también el avance que se fue informando.
fn run(file: &ModelFile, models: &Path) -> (Result<(), DownloadError>, Vec<u64>) {
    let mut progress = Vec::new();
    let result = download(file, models, &AtomicBool::new(false), &mut |bytes| {
        progress.push(bytes);
    });
    (result, progress)
}

fn assert_downloaded(models: &Path) {
    assert!(
        fs::read(models.join(NAME)).expect("modelo") == content(),
        "el archivo no es el esperado"
    );
    assert!(!models.join(PART).exists(), "quedó el .part");
}

#[test]
fn rf08_downloads_verifies_and_renames() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    // La carpeta de modelos todavía no existe en el primer arranque.
    let models = dir.path().join("models");
    let (url, server) = serve("200 OK", SIZE, content());
    let file = model(url);

    let (result, progress) = run(&file, &models);

    assert_eq!(result, Ok(()));
    assert_downloaded(&models);
    assert!(is_installed(&models, &file));
    assert!(verify(&models, &file).expect("lectura"));
    assert!(progress.is_sorted(), "avance: {progress:?}");
    assert_eq!(progress.last(), Some(&file.size));
    assert!(!server.join().expect("servidor").contains("range:"));
}

#[test]
fn rf08_resumes_a_partial_download() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    fs::write(dir.path().join(PART), &content()[..PARTIAL]).expect("descarga a medias");
    let (url, server) = serve(
        "206 Partial Content",
        SIZE - PARTIAL,
        content()[PARTIAL..].to_vec(),
    );
    let file = model(url);
    assert_eq!(partial_size(dir.path(), &file), PARTIAL as u64);

    let (result, progress) = run(&file, dir.path());

    assert_eq!(result, Ok(()));
    assert_downloaded(dir.path());
    // El avance cuenta lo que ya estaba en disco.
    assert!(progress[0] > PARTIAL as u64, "avance: {progress:?}");
    let request = server.join().expect("servidor");
    assert!(
        request.contains(&format!("range: bytes={PARTIAL}-")),
        "petición: {request}"
    );
}

#[test]
fn rf08_starts_over_when_the_server_ignores_range() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    fs::write(dir.path().join(PART), vec![b'x'; PARTIAL]).expect("descarga a medias");
    let (url, server) = serve("200 OK", SIZE, content());

    let (result, _) = run(&model(url), dir.path());

    assert_eq!(result, Ok(()));
    assert_downloaded(dir.path());
    assert!(server.join().expect("servidor").contains("range:"));
}

#[test]
fn rf08_oversized_partial_file_starts_over() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    fs::write(dir.path().join(PART), vec![b'x'; SIZE + 1]).expect("descarga a medias");
    let (url, server) = serve("200 OK", SIZE, content());
    let file = model(url);
    assert_eq!(partial_size(dir.path(), &file), 0);

    let (result, _) = run(&file, dir.path());

    assert_eq!(result, Ok(()));
    assert_downloaded(dir.path());
    assert!(!server.join().expect("servidor").contains("range:"));
}

#[test]
fn rf08_complete_partial_file_needs_no_network() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    fs::write(dir.path().join(PART), content()).expect("descarga completa");

    let (result, _) = run(&model(closed_url()), dir.path());

    assert_eq!(result, Ok(()));
    assert_downloaded(dir.path());
}

#[test]
fn rf08_wrong_hash_deletes_the_partial_file() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let mut damaged = content();
    damaged[SIZE / 2] ^= 1;
    let (url, _server) = serve("200 OK", SIZE, damaged);

    let (result, _) = run(&model(url), dir.path());

    assert_eq!(result, Err(DownloadError::Checksum));
    assert!(!dir.path().join(PART).exists());
    assert!(!dir.path().join(NAME).exists());
}

#[test]
fn rf08_dropped_connection_keeps_the_partial_file() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    // Anuncia el archivo completo y cierra a la mitad.
    let (url, _server) = serve("200 OK", SIZE, content()[..PARTIAL].to_vec());
    let file = model(url);

    let (result, _) = run(&file, dir.path());

    assert!(
        matches!(result, Err(DownloadError::Network(_))),
        "resultado: {result:?}"
    );
    assert!(!dir.path().join(NAME).exists());
    assert_eq!(partial_size(dir.path(), &file), PARTIAL as u64);

    // Sin red tampoco se pierde lo que ya estaba.
    let (result, _) = run(&model(closed_url()), dir.path());

    assert!(
        matches!(result, Err(DownloadError::Network(_))),
        "resultado: {result:?}"
    );
    assert!(fs::read(dir.path().join(PART)).expect(".part") == content()[..PARTIAL]);
}

#[test]
fn rf08_cancel_keeps_the_partial_file() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let (url, _server) = serve("200 OK", SIZE, content());
    let file = model(url);
    let cancel = AtomicBool::new(false);
    let mut progress = Vec::new();

    let result = download(&file, dir.path(), &cancel, &mut |bytes| {
        progress.push(bytes);
        cancel.store(true, Ordering::Relaxed);
    });

    assert_eq!(result, Err(DownloadError::Cancelled));
    assert_eq!(progress.len(), 1, "siguió leyendo: {progress:?}");
    assert!(!dir.path().join(NAME).exists());
    let part = fs::read(dir.path().join(PART)).expect(".part");
    assert_eq!(part.len() as u64, progress[0]);
    assert!(content().starts_with(&part));
}

#[test]
fn rf08_cancel_wins_over_a_network_error() {
    let dir = tempfile::tempdir().expect("carpeta temporal");

    let result = download(
        &model(closed_url()),
        dir.path(),
        &AtomicBool::new(true),
        &mut |_| {},
    );

    assert_eq!(result, Err(DownloadError::Cancelled));
}

#[test]
fn rf08_never_writes_more_than_the_expected_size() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let mut longer = content();
    longer.extend_from_slice(&[b'x'; 50_000]);
    let (url, _server) = serve("200 OK", longer.len(), longer);

    let (result, progress) = run(&model(url), dir.path());

    assert_eq!(result, Ok(()));
    assert_downloaded(dir.path());
    assert_eq!(progress.last(), Some(&(SIZE as u64)));
}

#[test]
fn rf08_unusable_folder_is_a_storage_error() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let not_a_folder = dir.path().join("models");
    fs::write(&not_a_folder, "").expect("archivo");

    let (result, _) = run(&model(closed_url()), &not_a_folder);

    assert!(
        matches!(result, Err(DownloadError::Storage(_))),
        "resultado: {result:?}"
    );
}

#[test]
#[ignore = "necesita internet"]
fn rf08_downloads_the_vad_from_hugging_face() {
    let dir = tempfile::tempdir().expect("carpeta temporal");
    let target = dir.path().join(VAD_MODEL.name);

    let (result, _) = run(&VAD_MODEL, dir.path());

    assert_eq!(result, Ok(()));
    assert!(verify(dir.path(), &VAD_MODEL).expect("lectura"));

    // Hugging Face redirige a otro servidor, que también debe aceptar `Range`.
    let half = VAD_MODEL.size / 2;
    let part = dir.path().join(format!("{}.part", VAD_MODEL.name));
    fs::rename(&target, &part).expect("renombrar");
    fs::OpenOptions::new()
        .write(true)
        .open(&part)
        .and_then(|file| file.set_len(half))
        .expect("recortar");

    let (result, progress) = run(&VAD_MODEL, dir.path());

    assert_eq!(result, Ok(()));
    assert!(verify(dir.path(), &VAD_MODEL).expect("lectura"));
    assert!(progress[0] > half, "empezó de cero: {progress:?}");
}
