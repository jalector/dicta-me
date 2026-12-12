//! Pruebas del pegado con el portapapeles (RF-04, RNF-08).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dicta_adapters::clipboard::{
    ArboardClipboard, ClipboardBackend, ClipboardContent, ClipboardInserter, PasteKeys,
};
use dicta_core::error::CoreError;
use dicta_core::ports::TextInserter;

/// Lo que pasó, en orden: cada lectura, escritura y Ctrl+V, con su momento.
#[derive(Debug, Clone, PartialEq)]
enum Call {
    Read,
    Write(ClipboardContent),
    Paste,
}

type Log = Arc<Mutex<Vec<(Call, Instant)>>>;

fn record(log: &Log, call: Call) {
    log.lock().unwrap().push((call, Instant::now()));
}

fn calls(log: &Log) -> Vec<Call> {
    log.lock().unwrap().iter().map(|(c, _)| c.clone()).collect()
}

/// Portapapeles falso: devuelve `previous` y puede fallar en la escritura número
/// `fail_write` (empezando en 0).
struct FakeClipboard {
    log: Log,
    previous: ClipboardContent,
    fail_write: Option<usize>,
    writes: Mutex<usize>,
}

impl ClipboardBackend for FakeClipboard {
    fn read(&self) -> ClipboardContent {
        record(&self.log, Call::Read);
        self.previous.clone()
    }

    fn write(&self, content: &ClipboardContent) -> Result<(), CoreError> {
        let mut writes = self.writes.lock().unwrap();
        let index = *writes;
        *writes += 1;
        if self.fail_write == Some(index) {
            return Err(CoreError::Insertion("portapapeles ocupado".into()));
        }
        record(&self.log, Call::Write(content.clone()));
        Ok(())
    }
}

struct FakeKeys {
    log: Log,
    fail: bool,
}

impl PasteKeys for FakeKeys {
    fn send_paste(&self) -> Result<(), CoreError> {
        if self.fail {
            return Err(CoreError::Insertion("sin teclado".into()));
        }
        record(&self.log, Call::Paste);
        Ok(())
    }
}

fn inserter(
    previous: ClipboardContent,
    fail_write: Option<usize>,
    fail_paste: bool,
    delay: Duration,
) -> (ClipboardInserter<FakeClipboard, FakeKeys>, Log) {
    let log: Log = Arc::default();
    let clipboard = FakeClipboard {
        log: Arc::clone(&log),
        previous,
        fail_write,
        writes: Mutex::new(0),
    };
    let keys = FakeKeys {
        log: Arc::clone(&log),
        fail: fail_paste,
    };
    (ClipboardInserter::new(clipboard, keys, delay), log)
}

fn text(value: &str) -> ClipboardContent {
    ClipboardContent::Text(value.to_owned())
}

#[test]
fn rf04_pastes_text_then_restores_previous_text() {
    let (inserter, log) = inserter(text("anterior"), None, false, Duration::ZERO);

    inserter.insert("Hola, mundo.").expect("pegado");

    assert_eq!(
        calls(&log),
        vec![
            Call::Read,
            Call::Write(text("Hola, mundo.")),
            Call::Paste,
            Call::Write(text("anterior")),
        ]
    );
}

#[test]
fn rf04_restores_previous_image() {
    let image = ClipboardContent::Image {
        width: 1,
        height: 1,
        rgba: vec![255, 0, 0, 255],
    };
    let (inserter, log) = inserter(image.clone(), None, false, Duration::ZERO);

    inserter.insert("texto").expect("pegado");

    assert_eq!(calls(&log).last(), Some(&Call::Write(image)));
}

#[test]
fn rf04_clears_clipboard_when_it_was_empty() {
    let (inserter, log) = inserter(ClipboardContent::Empty, None, false, Duration::ZERO);

    inserter.insert("texto").expect("pegado");

    assert_eq!(
        calls(&log).last(),
        Some(&Call::Write(ClipboardContent::Empty))
    );
}

#[test]
fn rf04_waits_restore_delay_before_restoring() {
    let delay = Duration::from_millis(50);
    let (inserter, log) = inserter(text("anterior"), None, false, delay);

    inserter.insert("texto").expect("pegado");

    let entries = log.lock().unwrap();
    let paste = entries.iter().find(|(c, _)| *c == Call::Paste).unwrap().1;
    let restore = entries.last().unwrap().1;
    assert!(
        restore.duration_since(paste) >= delay,
        "restauró a los {:?}",
        restore.duration_since(paste)
    );
}

#[test]
fn rf04_restore_failure_does_not_fail_insert() {
    // La segunda escritura (índice 1) es la restauración.
    let (inserter, log) = inserter(text("anterior"), Some(1), false, Duration::ZERO);

    assert_eq!(inserter.insert("texto"), Ok(()));
    assert_eq!(
        calls(&log),
        vec![Call::Read, Call::Write(text("texto")), Call::Paste]
    );
}

#[test]
fn rnf08_keeps_text_in_clipboard_when_paste_fails() {
    let (inserter, log) = inserter(text("anterior"), None, true, Duration::ZERO);

    let result = inserter.insert("texto");

    assert!(matches!(result, Err(CoreError::Insertion(_))));
    // No restaura: lo último escrito es el texto dictado.
    assert_eq!(calls(&log), vec![Call::Read, Call::Write(text("texto"))]);
}

#[test]
fn rnf08_reports_error_when_clipboard_write_fails() {
    let (inserter, log) = inserter(text("anterior"), Some(0), false, Duration::ZERO);

    let result = inserter.insert("texto");

    assert!(matches!(result, Err(CoreError::Insertion(_))));
    assert_eq!(calls(&log), vec![Call::Read]);
}

/// Teclado que no pega: la prueba no debe escribir en la terminal.
struct NoKeys;

impl PasteKeys for NoKeys {
    fn send_paste(&self) -> Result<(), CoreError> {
        Ok(())
    }
}

#[test]
#[ignore = "necesita una sesión de escritorio con portapapeles"]
fn rf04_system_clipboard_round_trip() {
    ArboardClipboard
        .write(&text("antes del dictado"))
        .expect("portapapeles");
    let inserter = ClipboardInserter::new(ArboardClipboard, NoKeys, Duration::from_millis(50));

    inserter.insert("texto dictado").expect("pegado");

    assert_eq!(ArboardClipboard.read(), text("antes del dictado"));
}
