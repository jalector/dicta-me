# dicta-me

App de escritorio de dictado por voz: el usuario mantiene un atajo, habla y el texto se pega donde está el cursor, en cualquier app. Funciona sin internet con Whisper local. Windows 10/11 en el MVP; macOS en la siguiente fase. No hay versión para móviles.

La especificación completa está en `docs/especificacion.md` y es la fuente de verdad. Léela entera antes de escribir código.

## Stack

- Núcleo: Rust, crate `crates/dicta-core` (dominio, puertos y máquina de estados).
- Adaptadores: `crates/dicta-adapters` (cpal, whisper-rs/whisper.cpp, portapapeles con arboard, enigo, archivos JSON y descarga de modelos con ureq) y `apps/desktop/src-tauri` (atajo global, comandos, eventos, bandeja y ventana de la píldora).
- CLI de medición: `crates/dicta-cli`, una segunda raíz de composición que dicta con los adaptadores reales y mide la latencia (RNF-01) y la precisión (RNF-02).
- Interfaz: Tauri 2 + React + TypeScript con Vite, en `apps/desktop/src`. Gestor de paquetes: pnpm.
- Pruebas: cargo test, Vitest, WebdriverIO + tauri-driver.

## Orden de trabajo

1. Sigue los módulos de la sección 9 de la especificación en orden: M1 Repositorio y CI, M2 Núcleo, M3 Adaptadores de Windows, M4 Interfaz, M5 Pruebas de extremo a extremo y M6 Despliegue.
2. Un módulo empieza solo cuando el anterior cumple su criterio de "Termina cuando".
3. No empieces M4 (interfaz) hasta cumplir la puerta de latencia RNF-01: texto insertado en 3 s o menos para 10 s de audio con el modelo rápido en una laptop de 4 núcleos sin GPU.
4. Cada tarea termina con pruebas y la CI en verde en Windows y macOS.

## Reglas de arquitectura

- Arquitectura hexagonal: toda entrada y salida (audio, voz a texto, pegado, atajo, almacenamiento) pasa por un trait de `dicta-core` con su adaptador.
- `dicta-core` no depende de crates de plataforma (tauri, cpal, enigo, arboard, whisper-rs). `deny.toml` y cargo-deny lo hacen cumplir.
- `apps/desktop/src-tauri/src/main.rs` es la raíz de composición: crea los adaptadores y los inyecta en el núcleo.
- La interfaz nunca llama a librerías de sistema: usa comandos de Tauri y escucha eventos.
- La transcripción corre en un hilo aparte; la interfaz nunca se bloquea.

## Reglas de producto

- El audio nunca se guarda en disco ni sale del equipo (RNF-03).
- La única llamada de red es la descarga del modelo en el primer arranque (RF-08), con verificación SHA-256.
- Si falla el pegado, el texto queda en el historial y en el portapapeles (RNF-08).
- Atajo por defecto: Ctrl+Alt+Espacio. Modelo por defecto: rápido (`ggml-base-q5_1.bin`).
- Toda la interfaz y los mensajes al usuario están en español.

## Convenciones

- Identificadores y código en inglés; comentarios, documentación y textos de la interfaz en español.
- Commits en español con Conventional Commits (`feat:`, `fix:`, `test:`, `docs:`, `chore:`) y los IDs que cubren, por ejemplo `feat(core): máquina de estados de la sesión [RF-01]`.
- Ramas (ADR 0007):
  - `spec-NN-slug` para implementar un spec de `specs/`, por ejemplo `spec-02-nucleo`. La crea `/spec-impl`.
  - `tipo/id-descripcion` para cambios fuera de un spec, por ejemplo `docs/rnf-06-spec-01-implementado` o `feat/rf-04-pegado-cursor`.
- Nombres de pruebas con el ID: `rf04_restores_clipboard_after_paste`.
- Las pruebas de `dicta-core` viven en `crates/dicta-core/tests/`, y `crates/dicta-core/src/` no lleva `#[cfg(test)]`. Así la cobertura mide solo código de producción (ADR 0008).
- Trabaja en ramas y abre pull requests. No hagas merge a `master`: lo aprueba una persona.

## Comandos

El módulo M1 crea el proyecto; mantén esta lista al día si cambia.

`pnpm --dir apps/desktop build` va antes de los comandos de Cargo: la app de Tauri no compila sin la carpeta `apps/desktop/dist/`.

```bash
# Antes de Cargo (desde la raíz)
pnpm --dir apps/desktop install
pnpm --dir apps/desktop build

# Rust
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov -p dicta-core --fail-under-lines 70
cargo deny check

# Interfaz y app (desde la raíz)
pnpm --dir apps/desktop lint
pnpm --dir apps/desktop test
pnpm --dir apps/desktop tauri dev
pnpm --dir apps/desktop tauri build --no-bundle

# Instalador (desde la raíz; solo Windows, ADR 0032)
cargo install --locked cargo-about --version 0.9.3 --features cli   # una sola vez
pnpm --dir apps/desktop release:build   # licencias de terceros e instalador, en target/release/bundle/nsis
pnpm --dir apps/desktop release:check   # 50 MB o menos, y sin DLL de Visual C++ (RNF-07)
pnpm --dir apps/desktop run licenses    # solo las licencias; lleva `run`: pnpm tiene un comando `licenses`

# Pruebas de extremo a extremo y recursos (desde la raíz; solo Windows, ADR 0026)
cargo install --locked tauri-driver --version 2.2.0   # una sola vez
pnpm --dir apps/desktop e2e:build       # deja la copia de prueba en target/release; ignora el micrófono
pnpm --dir apps/desktop e2e             # pulsa teclas reales: nadie debe usar el equipo
pnpm --dir apps/desktop e2e:resources   # memoria y CPU con el modelo preciso (RNF-05)
pnpm --dir apps/desktop tauri build --no-bundle   # al terminar, vuelve a dejar la app normal

# CLI de medición (desde la raíz; necesita los modelos, ver "Modelos" en el README)
cargo run --release -p dicta-cli -- bench --audio crates/dicta-adapters/tests/fixtures/quijote-10s.wav --no-paste
cargo run --release -p dicta-cli -- dictate
cargo run --release -p dicta-cli -- wer --corpus <chm150.parquet>   # precisión, unos 18 minutos (RNF-02)
cargo test -p dicta-adapters -- --ignored   # micrófono, escritorio y modelos
```

## Versión y publicación

- La versión vive solo en `[workspace.package]` de `Cargo.toml`. No la repitas en `tauri.conf.json` ni en `package.json`.
- Un tag `v*` sobre `master` crea un borrador en GitHub Releases (`.github/workflows/release.yml`). El tag y el botón de publicar son de una persona.
- Una licencia nueva se acepta en `deny.toml` y en `about.toml`.

## Definición de terminado de cada cambio

- Pruebas nuevas o actualizadas para lo que cambió.
- Sin advertencias de clippy ni de ESLint; formato aplicado.
- CI en verde en Windows y macOS.
- Pull request con los IDs que cubre y una línea de cómo probarlo a mano.
- Si cambia la arquitectura, actualiza los diagramas Mermaid de `docs/especificacion.md`.

## Decisiones

- Las decisiones de la especificación están cerradas, incluido el stack (Rust + Tauri 2). No las reabras sin un ADR nuevo que las sustituya.
- Si algo no está especificado, elige la opción más simple coherente con la especificación y regístrala en `docs/adr/` como archivo numerado (`0001-titulo-corto.md`) con tres secciones: Contexto, Decisión y Consecuencias.
