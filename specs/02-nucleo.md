# SPEC 02 — M2 · Núcleo

> **Estado:** Implementado
> **Depende de:** SPEC 01
> **Fecha:** 2026-12-11
> **Requerimientos:** RF-01 (lógica), RF-10 (lógica), RF-11 (lógica), RNF-09
> **Objetivo:** Implementar en `dicta-core` los modelos, los puertos, la máquina de estados y `DictationSession`, probados con adaptadores falsos y con una cobertura de 70 % o más exigida en la CI.

## 1. Por qué existe este spec

M2 construye el centro del hexágono: el núcleo que orquesta un dictado sin saber qué micrófono, motor de voz ni sistema operativo usa. M2 termina cuando la cobertura de `dicta-core` llega a 70 % o más (sección 9 de la especificación).

La especificación deja abiertos varios puntos que este spec cierra:

- Medir la cobertura necesita una herramienta y un paso en la CI. Este spec elige cargo-llvm-cov (ADR 0008).
- La especificación pide transcribir en un hilo aparte e ignorar el atajo mientras se transcribe. No dice quién crea los hilos ni cómo avisa el núcleo a la interfaz. Este spec pone los hilos en el núcleo y agrega el puerto `SessionObserver` (ADR 0010).
- Aplicar el diccionario personal (RF-11) es lógica de dominio. Esa lógica pasa de M4 a M2, y M4 conserva solo su pestaña en la interfaz (ADR 0009).
- En modo alternar, un dictado podría no terminar nunca. Este spec lo corta a los 5 minutos (ADR 0011).
- `CLAUDE.md` pide ramas `tipo/id-descripcion`, pero `/spec-impl` crea `spec-NN-slug`. Las dos convenciones conviven, cada una para su caso (ADR 0007).
- La PC de desarrollo tiene Node 24.14.0 y el repositorio fija 24.24.0. jsdom pide 24.15 o más, así que las pruebas de la interfaz no corren en esa PC.

La revisión de M1 dejó pendientes para M3 y M6. No entran aquí, pero quedan anotados en el alcance para que no se pierdan.

## 2. Alcance

**Entra:**

- Convención de ramas en `CLAUDE.md`: `spec-NN-slug` para implementar un spec y `tipo/id-descripcion` para cambios fuera de un spec.
- Versión exacta de Node (`24.24.0`) en los prerrequisitos del `README.md`.
- Modelos del dominio y `CoreError` en `dicta-core`.
- Los seis puertos de la sección 6.4 y el puerto nuevo `SessionObserver`.
- Máquina de estados pura: `SessionState`, `SessionInput` y la función `next`.
- Lógica del diccionario personal: reemplazos y prompt inicial de Whisper.
- `DictationSession` con un hilo de control y un hilo de transcripción, en modo mantener y en modo alternar.
- Pausa y reanudación de la sesión, y corte automático de la grabación a los 5 minutos.
- Adaptadores falsos para pruebas en `crates/dicta-core/tests/support/`.
- Cobertura con cargo-llvm-cov: componente `llvm-tools-preview`, paso en la CI y comando en `CLAUDE.md` y `README.md`.
- Cambios en `docs/especificacion.md`: diagramas de las secciones 6.1 y 6.2, fila Observer de la 6.3, puertos de la 6.4 y tabla de la sección 9.
- Cinco ADR en `docs/adr/`, del `0007` al `0011`.

**Fuera de alcance (para specs futuros):**

- Adaptadores reales de cpal, whisper-rs, enigo, portapapeles, atajo global y archivos JSON: M3.
- Pendientes de M3 que dejó M1:
  - Borrar `use dicta_core as _;` de `crates/dicta-adapters/src/lib.rs` cuando haya adaptadores reales.
  - Sumar cada plugin de Tauri (por ejemplo `tauri-plugin-global-shortcut` y `tauri-plugin-clipboard-manager`) a los `wrappers` de `tauri` en `deny.toml`.
- `serde` en los modelos para guardar ajustes e historial en JSON: M3, con su adaptador.
- VAD, descartar resultados de baja confianza y restaurar el portapapeles: M3.
- Raíz de composición en `main.rs`, comandos y eventos de Tauri: M3 y M4.
- Cambiar los ajustes con la sesión en marcha, incluido volver a registrar el atajo: M4.
- Nivel de audio para la onda de la píldora, y cuánto tiempo se muestra un error: M4.
- Pendientes de M6 que dejó M1: `[profile.release]` con LTO y `strip`, y los iconos propios de la app.
- Cobertura de `dicta-adapters` y de `dicta-desktop`.
- Subir reportes de cobertura a servicios externos (Codecov, Coveralls).
- Cancelar un dictado en curso. La especificación no lo pide.

## 3. Modelo de datos

Todo vive en `crates/dicta-core/src/`. Los identificadores van en inglés y los comentarios en español. `dicta-core` sigue sin dependencias: solo usa la biblioteca estándar.

**Archivos:**

| Archivo | Contenido |
| --- | --- |
| `lib.rs` | `VERSION` y los `pub mod` |
| `error.rs` | `CoreError` |
| `model.rs` | Modelos del dominio y `Settings` |
| `state.rs` | `SessionState`, `SessionError`, `SessionInput` y `next` |
| `ports.rs` | Traits de los puertos y `SessionEvent` |
| `dictionary.rs` | `apply` e `initial_prompt` |
| `session.rs` | `DictationSession`, `SessionPorts` y `SessionConfig` |

**Errores** (`error.rs`):

```rust
pub enum CoreError {
    Audio(String),         // no se pudo abrir, grabar o detener el micrófono
    Transcription(String), // falló el modelo de voz
    Insertion(String),     // falló el pegado
    Hotkey(String),        // no se pudo registrar el atajo
    Storage(String),       // no se pudieron leer o guardar ajustes o historial
}
```

`CoreError` implementa `std::error::Error` y `Display`, escrito a mano. Mensajes de `Display`:

| Variante | Mensaje |
| --- | --- |
| `Audio` | `Error del micrófono: {detalle}` |
| `Transcription` | `Error al transcribir: {detalle}` |
| `Insertion` | `Error al pegar el texto: {detalle}` |
| `Hotkey` | `No se pudo registrar el atajo: {detalle}` |
| `Storage` | `Error al leer o guardar datos: {detalle}` |

**Modelos** (`model.rs`):

```rust
pub struct AudioBuffer { pub samples: Vec<f32> } // PCM f32, 16 kHz, mono
pub enum Language { Spanish }
pub struct Transcript { pub text: String }
pub struct Hotkey(pub String);                   // "Ctrl+Alt+Space"; el adaptador lo traduce
pub enum HotkeyEvent { Pressed, Released }
pub enum DictationMode { Hold, Toggle }          // RF-10
pub enum ModelChoice { Fast, Accurate }          // RF-07
pub struct Replacement { pub from: String, pub to: String } // RF-11
pub struct HistoryEntry { pub text: String, pub created_at: SystemTime }

pub struct Settings {
    pub hotkey: Hotkey,               // por defecto "Ctrl+Alt+Space"
    pub mode: DictationMode,          // por defecto Hold
    pub microphone: Option<String>,   // None: micrófono predeterminado
    pub model: ModelChoice,           // por defecto Fast
    pub dictionary: Vec<Replacement>, // por defecto vacío
}
```

- `AudioBuffer` tiene la constante `SAMPLE_RATE = 16_000` y el método `duration()`.
- `Settings` implementa `Default` con los valores de los comentarios.
- La sesión no usa `microphone` ni `model`. Los adaptadores de M3 los leen al crearse.

**Máquina de estados** (`state.rs`):

```rust
pub enum SessionState { Idle, Recording, Transcribing, Inserting, Error(SessionError), Paused }
pub enum SessionError { Microphone, NoSpeech, Transcription, Paste }
pub enum SessionInput {
    Hotkey(HotkeyEvent), RecordingLimitReached, AudioFailed,
    TranscriptReady, NoSpeech, TranscriptionFailed,
    Inserted, PasteFailed, ErrorReported, Pause, Resume,
}

/// Siguiente estado, o `None` si la entrada se ignora en ese estado.
pub fn next(state: &SessionState, input: &SessionInput, mode: DictationMode) -> Option<SessionState>;
```

Las 14 transiciones válidas:

| Estado | Entrada | Modo | Siguiente |
| --- | --- | --- | --- |
| `Idle` | `Hotkey(Pressed)` | ambos | `Recording` |
| `Idle` | `AudioFailed` | ambos | `Error(Microphone)` |
| `Idle` | `Pause` | ambos | `Paused` |
| `Recording` | `Hotkey(Released)` | `Hold` | `Transcribing` |
| `Recording` | `Hotkey(Pressed)` | `Toggle` | `Transcribing` |
| `Recording` | `RecordingLimitReached` | ambos | `Transcribing` |
| `Recording` | `AudioFailed` | ambos | `Error(Microphone)` |
| `Transcribing` | `TranscriptReady` | ambos | `Inserting` |
| `Transcribing` | `NoSpeech` | ambos | `Error(NoSpeech)` |
| `Transcribing` | `TranscriptionFailed` | ambos | `Error(Transcription)` |
| `Inserting` | `Inserted` | ambos | `Idle` |
| `Inserting` | `PasteFailed` | ambos | `Error(Paste)` |
| `Error(_)` | `ErrorReported` | ambos | `Idle` |
| `Paused` | `Resume` | ambos | `Idle` |

Cualquier otra combinación devuelve `None`. Por ejemplo: el atajo en `Transcribing`, `Inserting` o `Paused`, o `Pause` fuera de `Idle`.

**Puertos** (`ports.rs`): los seis traits de la sección 6.4, con las mismas firmas y estos cambios:

- Todos los puertos exigen `Send` (por ejemplo, `pub trait AudioSource: Send`). Los hilos de la sesión son dueños de los adaptadores.
- Contrato de `HotkeyListener`: un solo `Pressed` por pulsación física y un solo `Released` al soltar. El adaptador filtra la autorrepetición del teclado.
- Contrato de `SettingsRepository::load`: si todavía no hay ajustes guardados, devuelve `Settings::default()`.
- Puerto nuevo para el patrón Observer:

```rust
pub enum SessionEvent {
    StateChanged(SessionState),
    HistoryAdded(HistoryEntry),
}

pub trait SessionObserver: Send {
    fn notify(&self, event: SessionEvent);
}
```

**Diccionario** (`dictionary.rs`):

```rust
pub fn apply(text: &str, dictionary: &[Replacement]) -> String;
pub fn initial_prompt(dictionary: &[Replacement]) -> Option<String>;
```

- `apply` busca cada `from` sin distinguir mayúsculas.
- Solo reemplaza la palabra o frase completa: el carácter anterior y el siguiente no son letras ni números.
- Aplica los reemplazos en el orden de la lista, cada uno a todas sus apariciones, y pone `to` tal cual.
- Ignora las entradas con `from` vacío.
- `initial_prompt` une con `", "` los `to` que tienen al menos una letra, sin repetir y en el orden de la lista.
- `initial_prompt` devuelve `None` si no queda ningún término.

Ejemplo con `[("punto y aparte", "\n"), ("dicta mi", "dicta-me")]`:

- `apply("Instala Dicta mi, punto y aparte", …)` devuelve `"Instala dicta-me, \n"`.
- `initial_prompt(…)` devuelve `Some("dicta-me")`.

**Sesión** (`session.rs`):

```rust
pub struct SessionPorts {
    pub audio: Box<dyn AudioSource>,
    pub transcriber: Box<dyn Transcriber>,
    pub inserter: Box<dyn TextInserter>,
    pub hotkeys: Box<dyn HotkeyListener>,
    pub settings: Box<dyn SettingsRepository>,
    pub history: Box<dyn HistoryRepository>,
    pub observer: Box<dyn SessionObserver>,
}

pub struct SessionConfig { pub max_recording: Duration } // por defecto 5 minutos

impl DictationSession {
    pub fn start(ports: SessionPorts, config: SessionConfig) -> Result<Self, CoreError>;
    pub fn pause(&self);
    pub fn resume(&self);
}
```

- `DictationSession` es `Send + Sync`, para que M4 pueda guardarla en el estado de Tauri.
- Al soltarla (`Drop`), descarta una grabación en curso, detiene sus hilos y los espera.

**Flujo de un dictado en el núcleo:**

1. `start` carga los ajustes, registra el atajo y arranca dos hilos de `std::thread` unidos por canales `std::sync::mpsc`. Si falla la carga o el registro, devuelve el error sin arrancar ningún hilo.
2. El callback del atajo solo envía el evento al canal del hilo de control. Nunca bloquea.
3. El hilo de control es dueño del estado, de `AudioSource` y de `SessionObserver`. Calcula cada transición con `next` y es el único que avisa al observador.
4. Con `Hotkey(Pressed)` en `Idle`, el control llama `AudioSource::start`. Si falla, pasa a `Error(Microphone)`; si funciona, a `Recording`.
5. En `Recording`, el control espera la entrada que corresponde al modo o que se cumpla `max_recording`. Entonces llama `AudioSource::stop`, envía el `AudioBuffer` al hilo de transcripción y pasa a `Transcribing`.
6. El hilo de transcripción es dueño de `Transcriber`, `TextInserter`, `HistoryRepository` y una copia del diccionario. Llama `transcribe` con `Language::Spanish` y el resultado de `initial_prompt`.
7. Si `transcribe` falla, avisa `TranscriptionFailed`. Si el texto queda vacío después de `trim`, avisa `NoSpeech`.
8. Si hay texto, aplica `dictionary::apply`, guarda la entrada con `HistoryRepository::append` y avisa `TranscriptReady` con esa entrada. El control emite `HistoryAdded` y pasa a `Inserting`.
9. Si `append` falla, el dictado sigue y el texto se pega igual.
10. El hilo de transcripción llama `TextInserter::insert`. Si funciona, el control pasa a `Idle`; si falla, a `Error(Paste)`.
11. Cada `Error(_)` se avisa al observador y pasa enseguida a `Idle` con `ErrorReported`.
12. Los eventos del atajo que llegan en `Transcribing`, `Inserting` o `Paused` se descartan al recibirse. Nunca quedan en cola para después.
13. El `AudioBuffer` solo viaja por el canal y se libera al terminar la transcripción. Nunca se escribe en disco (RNF-03).

**Adaptadores falsos** (`crates/dicta-core/tests/support/mod.rs`). Comparten su estado con la prueba mediante `Arc<Mutex<…>>`.

| Falso | Qué hace |
| --- | --- |
| `FakeAudioSource` | Devuelve un `AudioBuffer` fijo. Puede fallar en `start` o en `stop`. Cuenta las llamadas a `start`. |
| `FakeTranscriber` | Devuelve un texto fijo o un error. Guarda el idioma y el prompt recibidos. Puede esperar una señal (compuerta) antes de responder. |
| `FakeTextInserter` | Guarda los textos recibidos. Puede fallar. |
| `FakeHotkeyListener` | Guarda el callback para que la prueba dispare `Pressed` y `Released`. Puede fallar al registrar. |
| `InMemorySettingsRepository` | Devuelve los `Settings` que le da la prueba. |
| `InMemoryHistoryRepository` | Guarda las entradas en un `Vec`. |
| `ChannelObserver` | Envía cada `SessionEvent` a un canal. La prueba espera con `recv_timeout` de 2 s, nunca con `sleep`. |

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-02-nucleo` y un solo PR hacia `master`. Cada paso es un commit con Conventional Commits en español y los IDs que cubre, por ejemplo `feat(core): máquina de estados de la sesión [RF-01] [RF-10]`. Al final de cada paso pasan `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `cargo deny check`.

**Antes del paso 1.** La persona instala:

- Node `24.24.0`, la versión de `.node-version`. Con nvm-windows: `nvm install 24.24.0` y luego `nvm use 24.24.0`.
- cargo-llvm-cov: `cargo install --locked cargo-llvm-cov --version 0.9.4`.

Claude comprueba que `node --version` muestra `v24.24.0` y que `cargo llvm-cov --version` responde.

**Pasos:**

1. **Convenciones.** En `CLAUDE.md`, cambiar la regla de ramas:
   - `spec-NN-slug` para implementar un spec. La crea `/spec-impl`.
   - `tipo/id-descripcion` para cambios fuera de un spec, como `docs/rnf-06-spec-01-implementado`.

   En `README.md`, pedir Node `24.24.0` exacto, no solo "Node.js 24", y mostrar cómo instalarlo con nvm (nvm-windows en Windows). Crear `docs/adr/0007-nombres-de-ramas.md`. Verificación: `CLAUDE.md` nombra las dos convenciones y cuándo se usa cada una.
2. **Errores y modelos.** Crear `error.rs` y `model.rs` según la sección 3. Mover la prueba `rnf06_exposes_core_version` de `src/lib.rs` a `tests/version.rs`. Pruebas en `tests/model.rs`:
   - `rf01_default_hotkey_is_ctrl_alt_space`
   - `rf01_default_mode_is_hold`
   - `rf07_default_model_is_fast`
   - `rf02_default_microphone_is_system_default`
   - `rf02_audio_buffer_duration_uses_16_khz`
   - `rnf09_core_error_displays_spanish_message`

   Verificación: `cargo test -p dicta-core` pasa y `crates/dicta-core/src/` ya no contiene `#[cfg(test)]`.
3. **Máquina de estados.** Crear `state.rs` con los tipos, la función `next` y las 14 transiciones de la sección 3. Pruebas en `tests/state_machine.rs`:
   - `rf01_press_in_idle_starts_recording`
   - `rf01_release_in_hold_mode_starts_transcribing`
   - `rf10_press_in_toggle_mode_starts_transcribing`
   - `rf10_release_in_toggle_mode_is_ignored`
   - `rf01_hotkey_is_ignored_while_transcribing_inserting_or_paused`
   - `rf10_time_limit_starts_transcribing_in_both_modes`
   - `rf05_errors_return_to_idle_after_report`
   - `rnf08_paste_failure_ends_in_paste_error`
   - `rf06_pause_only_from_idle_and_resume_returns_to_idle`
   - `rf01_unlisted_combinations_are_ignored`: recorre todos los estados, entradas y modos, y comprueba `None` fuera de la tabla.

   Verificación: `cargo test -p dicta-core` pasa.
4. **Puertos y adaptadores falsos.** Crear `ports.rs` con los seis traits de la sección 6.4, el supertrait `Send`, `SessionEvent` y `SessionObserver`. Documentar en cada trait su contrato (sección 3). Crear `tests/support/mod.rs` con los falsos de la sección 3 y `#![allow(dead_code)]`, porque cada binario de prueba usa solo algunos. Prueba `rnf09_fakes_implement_every_port` en `tests/ports.rs`: convierte cada falso en su `Box<dyn …>`. Verificación: clippy pasa sin advertencias con `--all-targets`.
5. **Cobertura en la CI.**
   - Agregar `llvm-tools-preview` a los `components` de `rust-toolchain.toml`.
   - En `.github/workflows/ci.yml`, después de "Pruebas de Rust", agregar el paso "Instalar cargo-llvm-cov" con `taiki-e/install-action` y `tool: cargo-llvm-cov@0.9.4`.
   - Después, el paso "Cobertura de dicta-core (70 % de líneas)" con `cargo llvm-cov -p dicta-core --fail-under-lines 70`.
   - Agregar ese comando a la lista de comandos de `CLAUDE.md` y de `README.md`, y cargo-llvm-cov a los prerrequisitos de Windows y macOS del README.
   - En "Convenciones" de `CLAUDE.md`: las pruebas de `dicta-core` viven en `crates/dicta-core/tests/` y `src/` no lleva `#[cfg(test)]`.
   - En la sección 9 de la especificación, el "Termina cuando" de M2 dice: "Cobertura de 70 % o más en el núcleo, medida con cargo-llvm-cov en la CI".
   - Crear `docs/adr/0008-cobertura-con-cargo-llvm-cov.md`.

   Verificación: `rustup toolchain install` instala el componente y `cargo llvm-cov -p dicta-core --fail-under-lines 70` pasa en local. Los checks de la CI siguen llamándose `ci (windows-latest)` y `ci (macos-latest)`.
6. **Diccionario personal.** Crear `dictionary.rs` según la sección 3. Pruebas en `tests/dictionary.rs`:
   - `rf11_replaces_whole_phrase_ignoring_case`
   - `rf11_matches_accented_phrases_ignoring_case` (con `á`, `ñ` y `Ñ`)
   - `rf11_does_not_replace_inside_other_words`
   - `rf11_applies_replacements_in_list_order`
   - `rf11_ignores_empty_phrases`
   - `rf11_builds_initial_prompt_from_terms_with_letters`
   - `rf11_returns_no_prompt_for_empty_dictionary`

   En la tabla de la sección 9 de la especificación: M2 suma "lógica del diccionario personal" a su contenido y "RF-11 (lógica)" a sus requerimientos. En M4, "diccionario personal" pasa a "pestaña del diccionario personal". Crear `docs/adr/0009-diccionario-en-el-nucleo.md`. Verificación: `cargo test -p dicta-core` y la cobertura pasan.
7. **Sesión de dictado.** Crear `session.rs` con `SessionPorts`, `DictationSession::start(ports)` y `Drop`. Implementar los dos hilos y el flujo de la sección 3, salvo la pausa y el límite de grabación. Pruebas en `tests/session.rs`:
   - `rf01_hold_dictation_inserts_text_and_returns_to_idle`: comprueba el orden `Recording`, `Transcribing`, `HistoryAdded`, `Inserting`, `Idle`.
   - `rf10_toggle_dictation_inserts_text_and_returns_to_idle`
   - `rf01_ignores_hotkey_while_transcribing`: con la compuerta del transcriptor falso, `start` del audio se llama una sola vez.
   - `rf03_requests_spanish_transcription`
   - `rf11_passes_dictionary_terms_as_initial_prompt`
   - `rf11_applies_dictionary_before_insert`
   - `rf02_microphone_failure_reports_error_and_returns_to_idle`
   - `rf03_empty_transcript_reports_no_speech`
   - `rf03_transcriber_failure_reports_error`
   - `rnf08_paste_failure_keeps_text_in_history`
   - `rf01_start_fails_when_hotkey_cannot_register`
   - `rf01_session_is_send_and_sync`
   - `rnf09_drop_stops_session_threads`: después de soltar la sesión, un evento del atajo no hace nada.

   En la especificación:
   - Diagrama 6.1: el puerto `SessionObserver` en el núcleo y su adaptador "Emisor de eventos de Tauri" en `src-tauri`.
   - Diagrama 6.2: `Reposo → Error` y `Grabando → Error` por el micrófono, y el texto guardado en el historial antes de pegar.
   - Fila Observer de la 6.3: nombra el puerto `SessionObserver`.
   - Sección 6.4: el supertrait `Send`, los contratos de `HotkeyListener` y `SettingsRepository`, y el trait `SessionObserver`.

   Crear `docs/adr/0010-hilos-de-la-sesion.md`. Verificación: `cargo test -p dicta-core` pasa diez veces seguidas sin fallos, y la cobertura pasa.
8. **Pausa y límite de grabación.** Implementar `pause()` y `resume()`, que envían `Pause` y `Resume` al hilo de control. Agregar `SessionConfig` y el parámetro `config` a `start`. En `Recording`, el control espera con `recv_timeout` el tiempo que le queda; al vencer, usa `RecordingLimitReached`. Pruebas en `tests/session.rs`:
   - `rf06_paused_session_ignores_hotkey`
   - `rf06_resumed_session_accepts_hotkey`
   - `rf10_recording_stops_at_time_limit`, con `max_recording` de 50 ms.

   En el diagrama 6.2, `Grabando → Transcribiendo` también ocurre a los 5 minutos de grabación. Crear `docs/adr/0011-limite-de-grabacion.md`. Verificación: `cargo llvm-cov -p dicta-core --fail-under-lines 70` pasa, y al subir la rama y abrir el PR hacia `master`, `ci (windows-latest)` y `ci (macos-latest)` quedan en verde.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

- [ ] `CLAUDE.md` describe las dos convenciones de ramas y cuándo se usa cada una.
- [ ] `README.md` pide Node `24.24.0` y lista cargo-llvm-cov en los prerrequisitos de Windows y de macOS.
- [ ] `node --version` muestra `v24.24.0` en la PC de desarrollo, y `pnpm --dir apps/desktop test` pasa ahí.
- [ ] `crates/dicta-core/Cargo.toml` no tiene dependencias, y `cargo deny check` pasa.
- [ ] `crates/dicta-core/src/` no contiene `#[cfg(test)]`; todas las pruebas del núcleo están en `crates/dicta-core/tests/`.
- [ ] `ports.rs` define los seis traits de la sección 6.4 y `SessionObserver`, todos con el supertrait `Send`.
- [ ] `next` devuelve el estado de la tabla para las 14 transiciones de la sección 3 y `None` para cualquier otra combinación.
- [ ] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [ ] Ninguna prueba usa `thread::sleep` para esperar a la sesión.
- [ ] `cargo test -p dicta-core` pasa diez veces seguidas sin fallos.
- [ ] `cargo llvm-cov -p dicta-core --fail-under-lines 70` pasa en Windows.
- [ ] La CI corre el paso "Cobertura de dicta-core (70 % de líneas)" en `ci (windows-latest)` y en `ci (macos-latest)`, y ambos quedan en verde.
- [ ] Los diagramas 6.1 y 6.2, la fila Observer de la 6.3, los puertos de la 6.4 y la tabla de la sección 9 de `docs/especificacion.md` reflejan este spec.
- [ ] `docs/adr/` contiene los ADR `0007` a `0011`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [ ] El PR de M2 sale de la rama `spec-02-nucleo`, usa la plantilla y cita RF-01, RF-10, RF-11 y RNF-09.

## 6. Decisiones

- **Sí:** cargo-llvm-cov `0.9.4`, fijada en la CI y en el README (ADR 0008). Funciona en Rust estable con MSVC en Windows y en macOS.
- **No:** cargo-tarpaulin. Está pensado para Linux, y en Windows y macOS su soporte es parcial.
- **Sí:** la cobertura corre en los dos jobs de la matriz con el mismo comando. Los nombres de los checks protegidos no cambian.
- **No:** medir solo en `windows-latest`. Ahorra poco y rompe la simetría de la CI.
- **Sí:** umbral de 70 % por líneas (`--fail-under-lines`), como dice RNF-09.
- **No:** umbral por regiones. Es más estricto de lo que pide la especificación.
- **Sí:** `llvm-tools-preview` en los `components` de `rust-toolchain.toml`. La PC y la CI lo instalan igual con `rustup toolchain install`.
- **Sí:** todas las pruebas del núcleo en `crates/dicta-core/tests/`. cargo-llvm-cov excluye `tests/` del reporte, pero sí cuenta los `#[cfg(test)]` de `src/`. Así el 70 % mide solo código de producción.
- **No:** `#[coverage(off)]` para excluir pruebas. Solo existe en nightly.
- **Sí:** adaptadores falsos en `tests/support/mod.rs` con `#![allow(dead_code)]`.
- **No:** falsos públicos detrás de una feature `testing`. Nadie fuera del núcleo los necesita todavía.
- **Sí:** los hilos viven en el núcleo, con `std::thread` y `std::sync::mpsc` (ADR 0010). La regla de ignorar el atajo mientras se transcribe se prueba desde M2.
- **No:** núcleo síncrono con los hilos en `main.rs`. La concurrencia quedaría sin probar hasta M3.
- **No:** async con tokio. Agrega una dependencia grande y complica las pruebas.
- **Sí:** dos hilos, control y transcripción. Con uno solo, los eventos del atajo se encolarían durante la transcripción y empezarían una grabación al terminar.
- **Sí:** máquina de estados como `enum` más la función pura `next`. Es el patrón State al estilo de Rust: los estados imposibles no se pueden representar y la prueba recorre todas las combinaciones.
- **No:** patrón State clásico con `Box<dyn State>`. Más código y más difícil de probar en Rust.
- **Sí:** puerto nuevo `SessionObserver` con `StateChanged` e `HistoryAdded`. La sección 6.3 pide el patrón Observer, y la 6.4 no tenía un puerto de salida hacia la interfaz.
- **Sí:** solo el hilo de control avisa al observador. Los eventos llegan en orden y el observador solo necesita `Send`.
- **Sí:** todos los puertos exigen `Send`, y `DictationSession` es `Send + Sync`. M4 la guarda en el estado de Tauri.
- **Sí:** `Error` es transitorio: la sesión lo avisa y vuelve a `Idle` de inmediato. La píldora decide cuánto tiempo mostrarlo (M4).
- **No:** un estado `Error` que dura 3 segundos en el núcleo. Bloquearía el atajo y necesitaría un temporizador.
- **Sí:** transiciones nuevas `Reposo → Error` y `Grabando → Error` por el micrófono. La sección 5 nombra el error "sin micrófono", pero el diagrama 6.2 no lo tenía.
- **Sí:** guardar en el historial antes de pegar (RNF-08). Si el pegado falla o la app se cierra, el texto ya está guardado.
- **Sí:** si `append` falla, el texto se pega igual. Perder la entrada del historial es menos grave que perder el dictado.
- **Sí:** un texto vacío después de `trim` cuenta como "nada reconocido" (`NoSpeech`).
- **Sí:** la lógica del diccionario pasa a M2 (ADR 0009). Es lógica de dominio; M4 solo agrega la pestaña.
- **No:** dejar toda la lógica del diccionario en M4. La sesión tendría que cambiar otra vez en M4.
- **Sí:** reemplazos por frase completa, sin distinguir mayúsculas, en el orden de la lista y sin regex.
- **No:** texto exacto. "Punto y aparte" al inicio de una frase no coincidiría.
- **No:** expresiones regulares. Agregan el crate `regex` y son difíciles para alguien sin conocimientos técnicos.
- **Sí:** el prompt inicial une los `to` que tienen letras. Los reemplazos como `"\n"` no son términos.
- **Sí:** corte automático a los 5 minutos en ambos modos (ADR 0011), configurable con `SessionConfig` para las pruebas.
- **No:** grabar sin límite. Un dictado olvidado en modo alternar crece sin fin y tardaría minutos en transcribirse.
- **No:** corte a los 2 minutos. Cortaría dictados largos.
- **Sí:** `Hotkey` es texto (`"Ctrl+Alt+Space"`) y el adaptador lo traduce al formato del plugin.
- **No:** una estructura de teclas y modificadores. Más código sin beneficio en el MVP.
- **Sí:** el adaptador del atajo filtra la autorrepetición del teclado (M3), según el contrato de `HotkeyListener`.
- **No:** filtrar la autorrepetición en el núcleo. Un `Released` perdido dejaría el atajo bloqueado para siempre.
- **Sí:** `dicta-core` sigue sin dependencias en M2. `Display` va escrito a mano, sin `thiserror`.
- **No:** `serde` en M2. Llega en M3 con el adaptador de archivos JSON.
- **Sí:** `created_at: SystemTime`, que pone la sesión. Las pruebas comparan solo el texto.
- **No:** un puerto `Clock`. Nada en M2 depende de la hora exacta.
- **Sí:** las dos convenciones de ramas conviven (ADR 0007): `spec-NN-slug` para specs y `tipo/id-descripcion` para lo demás. Coincide con el historial del repositorio.
- **No:** solo `tipo/id-descripcion` con `AutoCreateBranch: false`. Obliga a crear la rama a mano antes de cada `/spec-impl`.
- **No:** solo `spec-NN-slug`. Los cambios sin spec se quedarían sin convención.
- **Sí:** Node `24.24.0` exacto en el README. Con 24.14.0, jsdom no corre y fallan las pruebas de la interfaz.
- **Sí:** los pendientes de M3 y M6 quedan anotados en el alcance, sin adelantarlos.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| `cpal::Stream` puede no ser `Send`, y `AudioSource` exige `Send`. | El adaptador de M3 abre el stream en su propio hilo y se comunica con él por canales. El contrato del puerto y el ADR 0010 lo explican. |
| Las pruebas con hilos fallan al azar. | Esperan eventos con `recv_timeout` de 2 s, nunca con `sleep`. El transcriptor falso usa una compuerta para fijar el orden. El paso 7 corre las pruebas diez veces seguidas. |
| El adaptador del atajo emite `Pressed` repetidos por la autorrepetición, y en modo alternar la grabación se corta al instante. | El contrato de `HotkeyListener` exige un solo `Pressed` por pulsación. M3 lo prueba con el atajo real. |
| `Drop` espera a que termine una transcripción en curso y la app tarda en cerrar. | Aceptado en M2: una transcripción dura segundos. Se revisa en M4 al salir desde la bandeja. |
| Si el transcriptor nunca responde, la sesión se queda en `Transcribing`. | Sin tiempo límite en M2. M3 mide la latencia real con whisper.cpp. |
| Un reemplazo deja puntuación suelta, por ejemplo `"Hola, \n."` con "punto y aparte". | Aceptado en M2. Se ajusta en M4 con dictados reales. |
| Pasar a minúsculas cambia la longitud en bytes de algunos caracteres y desplaza los índices al reemplazar. | Comparar carácter por carácter sobre el texto original. La prueba `rf11_matches_accented_phrases_ignoring_case` lo cubre. |
| Una versión nueva de cargo-llvm-cov cambia cómo mide. | Versión fijada en la CI (`0.9.4`) y en el README. Subirla es un PR explícito. |

## Lo que **no** está en este spec

- Adaptadores reales de audio, Whisper, pegado, atajo global y archivos JSON (M3).
- Borrar `use dicta_core as _;` de `dicta-adapters` y sumar los plugins de Tauri a los `wrappers` de `deny.toml` (M3).
- `serde`, VAD y restaurar el portapapeles (M3).
- Raíz de composición, comandos y eventos de Tauri (M3 y M4).
- Píldora, bandeja, ajustes, pestaña del diccionario y cambiar ajustes en marcha (M4).
- `[profile.release]` con LTO y `strip`, e iconos propios de la app (M6).
- Cobertura de `dicta-adapters` y `dicta-desktop`, y servicios externos de cobertura.
- Cancelar un dictado en curso.

Cada uno de estos temas, si llega, va en su propio spec.
