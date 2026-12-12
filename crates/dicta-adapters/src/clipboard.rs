//! Pegado del texto en la app activa (RF-04, RNF-08).
//!
//! Copia el texto al portapapeles con arboard, envía Ctrl+V (Cmd+V en macOS) con
//! enigo y restaura lo que había en el portapapeles (ADR 0014).

use std::borrow::Cow;
use std::time::Duration;

use dicta_core::error::CoreError;
use dicta_core::ports::TextInserter;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

/// Contenido del portapapeles que se sabe guardar y restaurar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardContent {
    Text(String),
    Image {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    Empty,
}

/// Acceso al portapapeles. Trait interno para probar el orden de `insert` sin
/// escritorio.
pub trait ClipboardBackend: Send {
    /// Lee el texto o la imagen. Cualquier otro formato, o un error, cuenta como `Empty`.
    fn read(&self) -> ClipboardContent;

    /// Escribe el contenido. `Empty` vacía el portapapeles.
    fn write(&self, content: &ClipboardContent) -> Result<(), CoreError>;
}

/// Envío del atajo de pegar. Trait interno, como `ClipboardBackend`.
pub trait PasteKeys: Send {
    /// Ctrl+V en Windows, Cmd+V en macOS.
    fn send_paste(&self) -> Result<(), CoreError>;
}

/// Espera antes de restaurar el portapapeles, para que la app de destino alcance a
/// leerlo después de recibir Ctrl+V.
pub const RESTORE_DELAY: Duration = Duration::from_millis(250);

/// Adaptador de `TextInserter`: pega con el portapapeles y restaura lo que había.
pub struct ClipboardInserter<C: ClipboardBackend, K: PasteKeys> {
    clipboard: C,
    keys: K,
    restore_delay: Duration,
}

impl<C: ClipboardBackend, K: PasteKeys> ClipboardInserter<C, K> {
    pub fn new(clipboard: C, keys: K, restore_delay: Duration) -> Self {
        Self {
            clipboard,
            keys,
            restore_delay,
        }
    }
}

impl<C: ClipboardBackend, K: PasteKeys> TextInserter for ClipboardInserter<C, K> {
    fn insert(&self, text: &str) -> Result<(), CoreError> {
        let previous = self.clipboard.read();

        self.clipboard
            .write(&ClipboardContent::Text(text.to_owned()))?;

        // Si Ctrl+V falla, no se restaura: el texto queda en el portapapeles (RNF-08).
        self.keys.send_paste()?;

        std::thread::sleep(self.restore_delay);
        // El texto ya se pegó: perder el portapapeles anterior no es un error del dictado.
        let _ = self.clipboard.write(&previous);
        Ok(())
    }
}

/// Inserción con el portapapeles y el teclado del sistema.
pub fn system_inserter() -> ClipboardInserter<ArboardClipboard, EnigoKeys> {
    ClipboardInserter::new(ArboardClipboard, EnigoKeys, RESTORE_DELAY)
}

/// Portapapeles del sistema con arboard. Crea su `arboard::Clipboard` en cada
/// llamada, así es `Send`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ArboardClipboard;

impl ClipboardBackend for ArboardClipboard {
    fn read(&self) -> ClipboardContent {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return ClipboardContent::Empty;
        };
        if let Ok(text) = clipboard.get_text() {
            return ClipboardContent::Text(text);
        }
        match clipboard.get_image() {
            Ok(image) => ClipboardContent::Image {
                width: image.width,
                height: image.height,
                rgba: image.bytes.into_owned(),
            },
            Err(_) => ClipboardContent::Empty,
        }
    }

    fn write(&self, content: &ClipboardContent) -> Result<(), CoreError> {
        let error = |e: arboard::Error| {
            CoreError::Insertion(format!("no se pudo usar el portapapeles: {e}"))
        };
        let mut clipboard = arboard::Clipboard::new().map_err(error)?;
        match content {
            ClipboardContent::Text(text) => clipboard.set_text(text.as_str()),
            ClipboardContent::Image {
                width,
                height,
                rgba,
            } => clipboard.set_image(arboard::ImageData {
                width: *width,
                height: *height,
                bytes: Cow::Borrowed(rgba),
            }),
            ClipboardContent::Empty => clipboard.clear(),
        }
        .map_err(error)
    }
}

/// Teclado del sistema con enigo. Crea su `Enigo` en cada llamada, así es `Send`.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnigoKeys;

impl PasteKeys for EnigoKeys {
    fn send_paste(&self) -> Result<(), CoreError> {
        let error = |e: &dyn std::fmt::Display| {
            CoreError::Insertion(format!("no se pudo enviar el atajo de pegar: {e}"))
        };
        let mut enigo = Enigo::new(&Settings::default()).map_err(|e| error(&e))?;
        let (modifier, v) = paste_keys();
        enigo
            .key(modifier, Direction::Press)
            .map_err(|e| error(&e))?;
        let pasted = enigo.key(v, Direction::Click).map_err(|e| error(&e));
        // Suelta el modificador aunque falle la V, para no dejarlo presionado.
        let released = enigo
            .key(modifier, Direction::Release)
            .map_err(|e| error(&e));
        pasted.and(released)
    }
}

/// Modificador y tecla V del atajo de pegar en cada sistema.
fn paste_keys() -> (Key, Key) {
    #[cfg(target_os = "windows")]
    {
        // Tecla virtual: funciona igual con cualquier distribución de teclado.
        (Key::Control, Key::V)
    }
    #[cfg(not(target_os = "windows"))]
    {
        (Key::Meta, Key::Unicode('v'))
    }
}
