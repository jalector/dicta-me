//! Adaptadores de dicta-me: implementan los puertos de `dicta-core`.
//!
//! Cada módulo envuelve una librería de plataforma o el sistema de archivos:
//! whisper-rs para la voz a texto y los nombres y carpetas de los modelos.

pub mod models;
pub mod whisper;
