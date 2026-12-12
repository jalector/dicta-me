//! Errores que devuelven los puertos del núcleo.

use std::fmt;

/// Error de un puerto. Cada variante lleva el detalle que da el adaptador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// No se pudo abrir, grabar o detener el micrófono.
    Audio(String),
    /// Falló el modelo de voz.
    Transcription(String),
    /// Falló el pegado.
    Insertion(String),
    /// No se pudo registrar el atajo.
    Hotkey(String),
    /// No se pudieron leer o guardar ajustes o historial.
    Storage(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Audio(detail) => write!(f, "Error del micrófono: {detail}"),
            Self::Transcription(detail) => write!(f, "Error al transcribir: {detail}"),
            Self::Insertion(detail) => write!(f, "Error al pegar el texto: {detail}"),
            Self::Hotkey(detail) => write!(f, "No se pudo registrar el atajo: {detail}"),
            Self::Storage(detail) => write!(f, "Error al leer o guardar datos: {detail}"),
        }
    }
}

impl std::error::Error for CoreError {}
