//! Adaptadores de dicta-me: implementan los puertos de `dicta-core`.
//!
//! Vacío en M1. Los adaptadores de cpal, whisper-rs, enigo y archivos JSON llegan en M3.

// Marca la dependencia como usada mientras el crate está vacío; evita el aviso
// `cargo::unused_dependencies`. Se borra en M3, cuando haya adaptadores reales.
use dicta_core as _;
// Igual para whisper-rs hasta que el paso 2 de SPEC 03 cree `WhisperTranscriber`.
use whisper_rs as _;
