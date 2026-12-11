//! Núcleo de dicta-me: dominio, puertos y máquina de estados.
//!
//! Este crate no depende de crates de plataforma (tauri, cpal, enigo, whisper-rs).
//! `deny.toml` lo hace cumplir.

/// Versión del núcleo; la ventana provisional la muestra.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnf06_exposes_core_version() {
        assert_eq!(VERSION, "0.1.0");
    }
}
