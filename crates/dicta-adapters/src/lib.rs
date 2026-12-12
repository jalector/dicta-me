//! Adaptadores de dicta-me: implementan los puertos de `dicta-core`.
//!
//! Cada módulo envuelve una librería de plataforma o el sistema de archivos:
//! cpal y rubato para el micrófono, whisper-rs para la voz a texto, arboard y enigo
//! para el pegado, y los nombres y carpetas de los modelos.

pub mod audio;
pub mod clipboard;
pub mod models;
pub mod whisper;
