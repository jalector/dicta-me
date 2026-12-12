# SPEC 01 — M1 · Repositorio y CI

> **Estado:** Implementado
> **Depende de:** ninguna
> **Fecha:** 2026-12-11
> **Requerimientos:** RNF-06
> **Objetivo:** Dejar el monorepo de dicta-me listo (workspace de Cargo, crates base y app Tauri provisional) con la CI de GitHub Actions en verde en Windows y macOS.

## 1. Por qué existe este spec

`docs/especificacion.md` define el MVP en seis módulos (sección 9). Es demasiado para un solo spec. Por eso hay un spec por módulo, y cada uno se escribe cuando termina el anterior. Este es el primero.

M1 termina cuando la CI pasa en Windows y macOS. Todo lo demás de este spec existe para que M2 empiece sobre una base que ya compila, se prueba y se revisa sola.

Este spec también corrige tres desajustes entre el repositorio y la especificación:

- La especificación está en la raíz como `project_specs.md`, pero `CLAUDE.md` y la sección 6.5 la ubican en `docs/especificacion.md`.
- `CLAUDE.md` y la sección 8 hablan de la rama `main`, pero el repositorio usa `master`.
- El repositorio es público y no tiene licencia.

## 2. Alcance

**Entra:**

- Mover `project_specs.md` a `docs/especificacion.md`.
- Cambiar la rama `main` por `master` en la sección 8 de la especificación y en `CLAUDE.md`.
- Licencia MIT: archivo `LICENSE` y una línea en la sección 7 de la especificación.
- `README.md` en español con los prerrequisitos de Windows y macOS y los comandos de `CLAUDE.md`.
- Versiones exactas en `rust-toolchain.toml`, `.node-version` y el campo `packageManager`.
- Workspace de Cargo con tres miembros: `dicta-core`, `dicta-adapters` y `dicta-desktop` (la app, en `apps/desktop/src-tauri`).
- `dicta-core` con la constante `VERSION` y su prueba, nada más.
- `dicta-adapters` vacío, con dependencia a `dicta-core`.
- `deny.toml` que prohíbe `tauri`, `cpal`, `enigo` y `whisper-rs` fuera de sus crates permitidos y revisa licencias, avisos de seguridad y orígenes.
- App Tauri 2 + React + TypeScript (Vite) con una ventana provisional que muestra la versión del núcleo mediante el comando `core_version`.
- Calidad de la interfaz: ESLint, Prettier, TypeScript estricto y Vitest.
- CI en `.github/workflows/ci.yml` con un job por sistema: `windows-latest` y `macos-latest`.
- Plantilla de pull request en `.github/pull_request_template.md`.
- Protección de `master`: PR obligatorio y CI verde, sin aprobaciones obligatorias.
- Seis ADR en `docs/adr/`, del `0001` al `0006` (ver el plan).

**Fuera de alcance (para specs futuros):**

- Puertos, modelos, `DictationSession`, adaptadores falsos y medición de cobertura: M2.
- whisper-rs, cpal, enigo y los plugins de atajo global y portapapeles: M3. Sus prerrequisitos (CMake, LLVM) se agregan al README en ese módulo.
- Píldora, bandeja, ajustes y quitar la ventana provisional: M4.
- WebdriverIO y tauri-driver: M5.
- Instaladores NSIS y .dmg, firma de código y GitHub Releases: M6.
- Job de CI en Linux.
- Hooks locales de git (lefthook, husky).
- Dependabot o Renovate.
- Aprobación obligatoria de PR por una segunda cuenta.
- Renombrar `master` a `main`.

## 3. Modelo de datos

M1 no introduce estructuras de dominio: los modelos y los puertos llegan en M2. Sí fija las configuraciones de las que depende todo lo demás y el primer contrato entre el núcleo y la interfaz.

**Workspace de Cargo** (`Cargo.toml` en la raíz, estado final de M1):

```toml
[workspace]
resolver = "3"
members = ["crates/dicta-core", "crates/dicta-adapters", "apps/desktop/src-tauri"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"
publish = false
```

**Núcleo** (`crates/dicta-core/src/lib.rs`):

```rust
/// Versión del núcleo; la ventana provisional la muestra.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
```

**Comando de Tauri** (`apps/desktop/src-tauri/src/main.rs`):

```rust
#[tauri::command]
fn core_version() -> &'static str {
    dicta_core::VERSION
}
```

**ViewModel** (`apps/desktop/src/viewmodels/useCoreVersion.ts`):

```ts
export type CoreVersionState =
  | { status: "loading" }
  | { status: "ready"; version: string }
  | { status: "error"; message: string };
```

**Identidad de la app** (`apps/desktop/src-tauri/tauri.conf.json`, claves relevantes):

```json
{
  "productName": "dicta-me",
  "version": "0.1.0",
  "identifier": "io.github.jalector.dictame",
  "app": { "windows": [{ "title": "dicta-me" }] }
}
```

El identificador define la carpeta de datos (`%APPDATA%\io.github.jalector.dictame` en Windows). Ahí vivirán los modelos, los ajustes y el historial a partir de M3.

**Reglas de dependencias** (`deny.toml`, secciones `graph` y `bans`):

```toml
[graph]
targets = ["x86_64-pc-windows-msvc", "x86_64-apple-darwin", "aarch64-apple-darwin"]

[bans]
deny = [
  { crate = "tauri", wrappers = ["dicta-desktop"] },
  { crate = "cpal", wrappers = ["dicta-adapters"] },
  { crate = "enigo", wrappers = ["dicta-adapters"] },
  { crate = "whisper-rs", wrappers = ["dicta-adapters"] },
]
```

Cada plugin de Tauri que se agregue después (por ejemplo `tauri-plugin-global-shortcut` en M3) se suma a los `wrappers` de `tauri`.

Licencias permitidas en `deny.toml`: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0-1.0 y MPL-2.0. Orígenes permitidos: solo crates.io.

**Textos de la ventana provisional:**

| Estado | Texto |
| --- | --- |
| Título (siempre) | `dicta-me` |
| `loading` | `Cargando…` |
| `ready` | `Núcleo v0.1.0` |
| `error` | `No se pudo leer la versión del núcleo` |

## 4. Plan de implementación

Todo el trabajo va en una sola rama y un solo PR hacia `master`. Cada paso es un commit con Conventional Commits en español y la etiqueta `[RNF-06]`.

**Antes del paso 1.** La persona instala los prerrequisitos. Claude comprueba que estos comandos responden antes de seguir: `rustup --version`, `cargo --version`, `cargo deny --version`, `node --version` (24.x) y `pnpm --version`.

- Windows: rustup con el toolchain MSVC, Visual Studio Build Tools con la carga de trabajo "Desarrollo para el escritorio con C++", WebView2 (ya viene en Windows 11), Node 24, pnpm con `corepack enable pnpm` y cargo-deny con `cargo install --locked cargo-deny`.
- macOS: Xcode Command Line Tools, rustup, Node 24, pnpm con `corepack enable pnpm` y cargo-deny.

**Pasos:**

1. **Documentación base.** Mover `project_specs.md` a `docs/especificacion.md`. En la especificación, cambiar `main` por `master` en la sección 8 y agregar a la sección 7: "El código de dicta-me se publica con licencia MIT." Crear `LICENSE` (MIT, año 2026, titular según `git config user.name`) y `README.md` con la descripción y los prerrequisitos de arriba. En `CLAUDE.md`, cambiar `main` por `master` y poner en inglés el ejemplo de nombre de prueba (`rf04_restores_clipboard_after_paste`). Crear `docs/adr/0001-rama-principal-master.md` y `docs/adr/0002-licencia-mit.md`. Verificación: `git status` muestra el renombre y ya no queda ninguna mención a la rama `main`.
2. **Versiones fijas.** Crear `rust-toolchain.toml` con la versión estable más reciente de Rust ese día, como canal exacto, y los componentes `rustfmt` y `clippy`. Crear `.node-version` con la versión LTS más reciente de Node 24. Crear `docs/adr/0003-versiones-fijas.md`. Verificación: `rustup show active-toolchain` muestra la versión fijada.
3. **Workspace de Cargo.** Crear el `Cargo.toml` raíz con `crates/dicta-core` y `crates/dicta-adapters` como miembros (la app se suma en el paso 5). `dicta-core` exporta `VERSION` y tiene la prueba `rnf06_exposes_core_version`. `dicta-adapters` queda vacío y depende de `dicta-core`. Agregar `target/` a `.gitignore`. Verificación: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` pasan.
4. **cargo-deny.** Crear `deny.toml` con `graph`, `bans`, licencias, avisos de seguridad y orígenes, según la sección 3. Crear `docs/adr/0004-cargo-deny-con-wrappers.md`. Verificación: `cargo deny check` pasa. Prueba negativa a mano: agregar `cpal` como dependencia de `dicta-core` hace fallar `cargo deny check bans`; el cambio se revierte sin commit.
5. **App Tauri.** Crear `apps/desktop` con la plantilla oficial de Tauri 2 (React + TypeScript + Vite, con pnpm). Ajustes sobre la plantilla:
   - El paquete Rust se llama `dicta-desktop` y se suma a los miembros del workspace.
   - `src-tauri/src/main.rs` es el único archivo fuente: sin `lib.rs`.
   - Se quitan el comando de ejemplo `greet` y `tauri-plugin-opener`.
   - Identidad según la sección 3, `packageManager` con la versión exacta de pnpm y textos en español.

   Agregar `node_modules/` y `dist/` a `.gitignore`. Agregar a `CLAUDE.md` que `pnpm --dir apps/desktop build` va antes de los comandos de Cargo. Crear `docs/adr/0005-identificador-de-la-app.md`. Verificación: `pnpm --dir apps/desktop tauri dev` abre una ventana titulada "dicta-me", y `cargo deny check` sigue pasando.
6. **Calidad de la interfaz.** Configurar en `apps/desktop`:
   - ESLint (`eslint.config.js`) con typescript-eslint en modo estricto, el plugin de hooks de React y eslint-config-prettier.
   - Prettier (`.prettierrc.json`) y TypeScript con `"strict": true`.
   - Vitest con jsdom y Testing Library.
   - Scripts: `lint` (ESLint, `prettier --check` y `tsc --noEmit`), `test` (`vitest run`) y `format` (`prettier --write .`).

   Primera prueba: `rnf06_renders_app_title` renderiza `App` y encuentra "dicta-me". Verificación: `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test` pasan sin advertencias.
7. **Versión del núcleo en la ventana.** Registrar el comando `core_version` en `main.rs`. Crear el hook `src/viewmodels/useCoreVersion.ts` y el componente `src/components/PlaceholderWindow.tsx`, que pinta los tres estados de la sección 3. Agregar las pruebas de Vitest con `mockIPC` de `@tauri-apps/api/mocks`: `rnf06_returns_core_version_when_command_succeeds` y `rnf06_returns_error_when_command_fails`. Verificación: `pnpm --dir apps/desktop tauri dev` muestra "Núcleo v0.1.0".
8. **CI y plantilla de PR.** Crear `.github/workflows/ci.yml`:
   - Corre en `pull_request` y `push` hacia `master`. `concurrency` cancela las corridas anteriores de la misma rama.
   - Job `ci` con matriz `os: [windows-latest, macos-latest]` y `fail-fast: false`.
   - Preparación: checkout, Rust según `rust-toolchain.toml`, caché con `Swatinem/rust-cache`, pnpm con `pnpm/action-setup` (`package_json_file: apps/desktop/package.json`), Node según `.node-version` con caché de pnpm.
   - Revisiones, en este orden: `pnpm install --frozen-lockfile`, `lint`, `test`, `build`, `cargo fmt --all --check`, clippy, `cargo test --workspace`, cargo-deny instalado con `taiki-e/install-action` y `cargo deny check`, y al final `pnpm --dir apps/desktop tauri build --debug --no-bundle`.

   Crear `.github/pull_request_template.md` en español con: IDs que cubre, qué cambia, una línea de cómo probarlo a mano y la lista de "Definición de terminado" de `CLAUDE.md`. Verificación: al subir la rama y abrir el PR hacia `master`, las revisiones `ci (windows-latest)` y `ci (macos-latest)` quedan en verde.
9. **Protección de `master`.** Con la confirmación previa de la persona, Claude aplica la protección con `gh api` sobre `repos/jalector/dicta-me/branches/master/protection`:
   - PR obligatorio con 0 aprobaciones.
   - Revisiones obligatorias `ci (windows-latest)` y `ci (macos-latest)`.
   - Aplica también a administradores.
   - Sin force-push ni borrado.

   Crear `docs/adr/0006-proteccion-de-master.md`. Verificación: `gh api repos/jalector/dicta-me/branches/master/protection` muestra esa configuración y el PR de M1 marca ambas revisiones como obligatorias.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

- [x] `docs/especificacion.md` existe con el contenido de `project_specs.md`, y `project_specs.md` ya no está en la raíz.
- [x] Ni `CLAUDE.md` ni `docs/especificacion.md` mencionan una rama `main`.
- [x] `LICENSE` contiene la licencia MIT y la sección 7 de la especificación la menciona.
- [x] `README.md` lista los prerrequisitos de Windows y de macOS y los comandos de `CLAUDE.md`.
- [x] `rust-toolchain.toml`, `.node-version` y `packageManager` fijan versiones exactas, no rangos ni canales.
- [x] En un clon limpio en Windows, después de `pnpm --dir apps/desktop install` y `pnpm --dir apps/desktop build`, pasan `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `cargo deny check`.
- [x] Agregar `cpal` como dependencia de `dicta-core` hace fallar `cargo deny check bans` (comprobado a mano, sin commit).
- [x] `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test` pasan sin advertencias, con las tres pruebas `rnf06_*` de Vitest.
- [x] `pnpm --dir apps/desktop tauri dev` abre una ventana titulada "dicta-me" que muestra "Núcleo v0.1.0".
- [x] `tauri.conf.json` tiene `"identifier": "io.github.jalector.dictame"`.
- [x] `apps/desktop/src-tauri/src` contiene `main.rs` y no contiene `lib.rs`.
- [x] El PR de M1 usa la plantilla y muestra `ci (windows-latest)` y `ci (macos-latest)` en verde.
- [x] `master` exige PR y las dos revisiones de CI, con 0 aprobaciones, también para administradores.
- [x] `docs/adr/` contiene los ADR `0001` a `0006`, cada uno con las secciones Contexto, Decisión y Consecuencias.

## 6. Decisiones

- **Sí:** un spec por módulo, escrito cuando termina el anterior; hoy solo M1. Los specs posteriores aprovechan lo aprendido.
- **No:** escribir los seis specs hoy. Los de M4 a M6 quedarían viejos después de la puerta de latencia de M3.
- **Sí:** quedarse con `master` y corregir `CLAUDE.md` y la sección 8 (ADR 0001).
- **No:** renombrar la rama a `main`.
- **Sí:** la especificación vive en `docs/especificacion.md`, como ya dicen `CLAUDE.md` y la sección 6.5.
- **Sí:** prerrequisitos instalados a mano por la persona y documentados en el README.
- **No:** que Claude los instale con winget. Visual Studio Build Tools pide permisos de administrador.
- **Sí:** licencia MIT, registrada en `LICENSE` y en la sección 7 (ADR 0002). Es la misma de whisper.cpp y Tauri.
- **No:** doble licencia MIT o Apache-2.0. Tampoco publicar sin licencia.
- **Sí:** licencias permisivas más MPL-2.0 en `deny.toml`. Tauri trae dependencias MPL-2.0 (cssparser, selectors), y MPL-2.0 es compatible con distribuir bajo MIT. Una licencia nueva entra a la lista en un PR que la justifique.
- **No:** licencias GPL, LGPL o AGPL en las dependencias.
- **Sí:** versiones exactas de Rust, Node y pnpm (ADR 0003). La CI y la PC compilan con lo mismo, y subir de versión es un PR explícito.
- **No:** canal `stable` sin fijar. Un clippy nuevo podría romper la CI sin cambios en el código.
- **Sí:** un solo `deny.toml` con `wrappers` y un solo `cargo deny check` (ADR 0004), como dicen la especificación y `CLAUDE.md`.
- **No:** dos revisiones separadas, una del workspace y otra de `dicta-core`. Es un comando más y obliga a cambiar `CLAUDE.md`.
- **Sí:** `[graph] targets` con Windows y macOS. El resultado de cargo-deny es el mismo en ambos runners e ignora las dependencias exclusivas de Linux.
- **Sí:** instalar cargo-deny en la CI con `taiki-e/install-action`.
- **No:** `EmbarkStudios/cargo-deny-action`. Corre en Docker y solo funciona en runners de Linux.
- **Sí:** identificador `io.github.jalector.dictame` (ADR 0005). Se basa en un dominio que la persona controla y no termina en `.app`, que en macOS choca con la extensión de los bundles.
- **No:** `com.dictame.desktop`. El dominio `dictame.com` no es de la persona.
- **Sí:** `master` con PR obligatorio, CI verde y 0 aprobaciones, también para administradores (ADR 0006). Claude abre los PR con la cuenta de la persona, y GitHub no deja aprobar los propios PR: el merge de la persona es la revisión humana.
- **No:** exigir 1 aprobación. Bloquearía todos los merges con una sola cuenta.
- **No:** dejar `master` sin protección.
- **Sí:** la CI revisa calidad y compila la app con `tauri build --debug --no-bundle`.
- **No:** cobertura en M1 (llega en M2 con su umbral del 70 %), instaladores (M6) ni job de Linux (fuera de las plataformas del proyecto).
- **Sí:** ventana provisional que muestra la versión del núcleo. Prueba de punta a punta que React, un comando de Tauri y `dicta-core` están conectados. Se quita en M4.
- **No:** ventana vacía de la plantilla. No prueba la conexión con el núcleo.
- **Sí:** sin hooks locales; solo CI.
- **No:** lefthook. Es una herramienta más que instalar en cada máquina.
- **Sí:** `apps/desktop/src-tauri` es miembro del workspace. Hay un solo `Cargo.lock`, y `cargo clippy --workspace` también cubre la app.
- **Sí:** sin `lib.rs` en `src-tauri`; `main.rs` es la raíz de composición, como dice la sección 6.1.
- **No:** la división `lib.rs` + `main.rs` de la plantilla de Tauri. Existe para móviles, que están fuera del proyecto.
- **Sí:** sin `package.json` en la raíz. pnpm vive solo en `apps/desktop`, como en los comandos de `CLAUDE.md`.
- **Sí:** el script `lint` corre ESLint, Prettier y `tsc`, así los comandos de `CLAUDE.md` no cambian.
- **Sí:** nombres de prueba en inglés con el ID como prefijo (`rnf06_exposes_core_version`). La sección 8 de la especificación manda identificadores en inglés, así que se corrige el ejemplo en español de `CLAUDE.md`.
- **Sí:** Rust edición 2024 con `resolver = "3"`.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Tauri no compila sin la carpeta `dist/`, así que clippy y `cargo test` fallan en un clon limpio. | La CI corre `pnpm build` antes de Cargo, y `CLAUDE.md` lo documenta en sus comandos. |
| Un aviso nuevo de RUSTSEC en una dependencia de Tauri rompe la CI sin cambios en el código. | Se ignora en `deny.toml` con un comentario, el enlace al aviso y el motivo, en un PR propio. |
| La primera compilación de Tauri en Windows tarda más de 10 minutos. | Caché con `Swatinem/rust-cache` y compilación `--debug`, sin instalador. |
| Si se renombra el job o la matriz, la protección de `master` espera revisiones que ya no existen y bloquea todos los merges. | El ADR 0006 registra los nombres exactos. Renombrar el job obliga a actualizar la protección en el mismo PR. |
| Un plugin nuevo de Tauri hace fallar `cargo deny check` por la prohibición de `tauri`. | El fallo es intencional y nombra el crate. Se agrega el plugin a los `wrappers` en el mismo PR (sección 3). |

## Lo que **no** está en este spec

- Puertos, `DictationSession`, adaptadores falsos ni cobertura (M2).
- Audio, Whisper, pegado ni atajo global (M3).
- Píldora, bandeja ni ajustes (M4).
- Pruebas de extremo a extremo (M5).
- Instaladores, firma ni publicación (M6).
- Job de Linux, hooks locales, Dependabot ni aprobación obligatoria de PR.
- Renombrar `master` a `main`.

Cada uno de estos temas, si llega, va en su propio spec.
