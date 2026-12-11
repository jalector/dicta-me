# 0004. Un solo `deny.toml` con `wrappers`

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

La arquitectura es hexagonal: `dicta-core` no puede depender de crates de plataforma (tauri, cpal, enigo, whisper-rs). La especificación y `CLAUDE.md` piden que cargo-deny lo compruebe en la CI con un solo comando, `cargo deny check`.

Esos crates sí son legítimos en otros miembros del workspace: cpal, enigo y whisper-rs en `dicta-adapters`, y tauri en la app `dicta-desktop`. Prohibirlos en todo el workspace no sirve. Revisar `dicta-core` por separado agrega un comando y obliga a cambiar `CLAUDE.md`.

Además, el repositorio debe revisar licencias, avisos de seguridad y orígenes de las dependencias.

## Decisión

Un solo `deny.toml` en la raíz, revisado con `cargo deny check`:

- `[bans]` prohíbe cada crate de plataforma con `wrappers`: solo puede entrar al grafo como dependencia directa de su crate permitido.
  - `tauri`: solo `dicta-desktop`.
  - `cpal`, `enigo` y `whisper-rs`: solo `dicta-adapters`.
- `[graph] targets` limita el análisis a `x86_64-pc-windows-msvc`, `x86_64-apple-darwin` y `aarch64-apple-darwin`.
- `[licenses]` permite MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0-1.0 y MPL-2.0. GPL, LGPL y AGPL quedan fuera.
- `[advisories]` revisa los avisos de RustSec sin ignorar ninguno.
- `[sources]` solo acepta crates.io.

En la CI, cargo-deny se instala con `taiki-e/install-action`. `EmbarkStudios/cargo-deny-action` se descarta porque corre en Docker y solo funciona en runners de Linux.

## Consecuencias

- Si `dicta-core` agrega un crate de plataforma, `cargo deny check bans` falla y nombra el crate.
- Cada plugin de Tauri que se agregue después (por ejemplo `tauri-plugin-global-shortcut` en M3) depende de `tauri`, así que hace fallar la revisión hasta sumarse a los `wrappers` de `tauri` en el mismo PR. El fallo es intencional.
- El resultado es el mismo en los runners de Windows y macOS, y las dependencias exclusivas de Linux no cuentan.
- Un aviso nuevo de RustSec puede romper la CI sin cambios en el código. Se ignora en `deny.toml` en un PR propio, con un comentario, el enlace al aviso y el motivo.
- Una licencia nueva entra a la lista en un PR que la justifique.
