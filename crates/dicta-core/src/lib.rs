//! Núcleo de dicta-me: dominio, puertos y máquina de estados.
//!
//! Este crate no depende de crates de plataforma (tauri, cpal, enigo, whisper-rs).
//! `deny.toml` lo hace cumplir.

pub mod dictionary;
pub mod error;
pub mod model;
pub mod ports;
pub mod session;
pub mod state;

/// Versión del núcleo: la del workspace de Cargo.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
