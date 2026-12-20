# SPEC 03 — M3 · Adaptadores de Windows

> **Estado:** Implementado
> **Depende de:** SPEC 01, SPEC 02
> **Fecha:** 2026-12-12
> **Requerimientos:** RF-01, RF-02, RF-03, RF-04, RNF-01, RNF-03, RNF-04, RNF-08
> **Objetivo:** Conectar el núcleo con el micrófono, Whisper, el portapapeles, el atajo global y archivos JSON en Windows, y demostrar con la CLI `dicta-cli` que un dictado de 10 s se pega en 3 s o menos en un runner de 4 núcleos sin GPU.

## 1. Por qué existe este spec

M3 lleva el núcleo de M2 al mundo real: micrófono, motor de voz, pegado, atajo global y archivos. Termina con la puerta de latencia (RNF-01). Si el dictado local no es lo bastante rápido, M4 no empieza (sección 9 de la especificación).

M3 toca seis áreas. Se propuso dividirlo en dos specs, y la persona eligió uno solo. Por eso el plan tiene nueve pasos, cada uno con su commit.

La especificación deja abiertos varios puntos que este spec cierra:

- La PC de desarrollo (Ryzen 7 5800X de 8 núcleos con RTX 3080 Ti) no representa una laptop de 4 núcleos sin GPU. La puerta se mide en la CI, en un runner `windows-latest` de 4 vCPU sin GPU (ADR 0016).
- La CLI debe pegar, pero la especificación pone el portapapeles en el plugin de Tauri, que no corre fuera de la app. El portapapeles pasa a arboard en `dicta-adapters`, la librería que ese plugin usa por dentro (ADR 0014).
- El VAD de whisper.cpp (Silero) necesita un segundo archivo de modelo, que la especificación no menciona (ADR 0013).
- La descarga del modelo (RF-08) llega en M4, pero M3 ya necesita los modelos en disco. En M3 se bajan a mano con los comandos del README.
- whisper-rs se publica con licencia Unlicense, que `deny.toml` no permite. whisper.cpp necesita CMake para compilar, y generar sus bindings necesita LLVM (ADR 0012).
- Los ajustes y el historial necesitan un formato de archivo con versión y un plan para archivos dañados (ADR 0015).
- La interfaz de M4 necesita un contrato para los eventos de la sesión (ADR 0017).

También cierra los pendientes que M1 y M2 dejaron para M3:

- Borrar `use dicta_core as _;` de `dicta-adapters`.
- Sumar el plugin del atajo a los `wrappers` de `tauri` en `deny.toml`.
- El formato JSON de ajustes e historial.
- El VAD y el descarte de resultados de baja confianza.
- La restauración del portapapeles.
- La raíz de composición en `main.rs`.

## 2. Alcance

**Entra:**

- Compilación de whisper.cpp: CMake como prerrequisito, bindings incluidos en whisper-rs-sys y `opt-level = 3` para whisper en el perfil dev.
- Cambios en `deny.toml`: licencia Unlicense, `arboard` solo en `dicta-adapters` y el plugin del atajo en los `wrappers` de `tauri`.
- En `dicta-adapters`:
  - `WhisperTranscriber`, con VAD Silero y descarte de resultados de baja confianza.
  - `CpalAudioSource`, que abre el micrófono al presionar y entrega PCM de 16 kHz mono.
  - `ClipboardInserter`, que pega con arboard y Ctrl+V de enigo, y restaura el texto o la imagen que había.
  - `JsonSettingsRepository` y `JsonHistoryRepository`, con DTOs versionados.
  - Nombres y carpeta de los modelos.
- Audio fijo de 10 s (LibriVox, *Don Quijote*) en `crates/dicta-adapters/tests/fixtures/`.
- Crate nuevo `crates/dicta-cli` con los subcomandos `bench` y `dictate`.
- Workflow `.github/workflows/latency.yml`, que mide la puerta en `windows-latest`.
- En `apps/desktop/src-tauri`:
  - `TauriHotkeyListener` con `tauri-plugin-global-shortcut` y filtro de autorrepetición.
  - `TauriSessionObserver`, que emite los eventos `session:state-changed` y `session:history-added`.
  - Raíz de composición en `main.rs`, que arranca `DictationSession` con los adaptadores reales.
- Documentación:
  - `README.md`: CMake, modelos y CLI.
  - `CLAUDE.md`: portapapeles, CLI y comandos.
  - Secciones 3, 6.1, 6.5, 7, 8 y 9 de la especificación.
- Seis ADR en `docs/adr/`, del `0012` al `0017`.

**Fuera de alcance (para specs futuros):**

- Descarga del modelo dentro de la app, con barra de progreso y verificación SHA-256 (RF-08): M4.
- Píldora, bandeja, ajustes, pausa desde la bandeja y primer arranque: M4.
- Cambiar los ajustes con la sesión en marcha y volver a registrar el atajo: M4.
- Avisos visibles cuando falta el modelo o el atajo está ocupado: M4. En M3 solo salen en la consola.
- Nivel de audio para la onda de la píldora: M4.
- Tecleo simulado con enigo como método alterno, y elegir en los ajustes entre pegar y teclear.
- Excluir el texto dictado del historial del portapapeles de Windows (Win+V).
- Restaurar formatos del portapapeles que no sean texto o imagen, como archivos o texto con formato.
- Aceleración por GPU (CUDA, Vulkan, Metal, Core ML).
- Comportamiento propio de macOS: Cmd+V y permisos de micrófono y Accesibilidad. En M3, macOS solo compila y pasa las pruebas en la CI.
- Precisión (RNF-02) y consumo de recursos (RNF-05): M5.
- Hacer obligatorio el check de latencia en la protección de `master`.
- Cobertura de `dicta-adapters`, `dicta-cli` y `dicta-desktop`.
- Compilación portable de whisper.cpp (sin `GGML_NATIVE`), `[profile.release]` con LTO y `strip`, e iconos propios de la app: M6.
- Mantener el micrófono abierto o grabar un poco antes de presionar el atajo.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. `dicta-core` no cambia y sigue sin dependencias.

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `.cargo/config.toml` | `WHISPER_DONT_GENERATE_BINDINGS = "1"` en `[env]` |
| `Cargo.toml` | Miembro `crates/dicta-cli` y `opt-level = 3` para `whisper-rs` y `whisper-rs-sys` en `[profile.dev.package]` |
| `crates/dicta-adapters/src/lib.rs` | Los `pub mod`, sin `use dicta_core as _;` |
| `crates/dicta-adapters/src/models.rs` | Nombres de archivo de los modelos y carpeta de datos |
| `crates/dicta-adapters/src/whisper.rs` | `WhisperTranscriber` y el filtro de segmentos |
| `crates/dicta-adapters/src/audio.rs` | `CpalAudioSource`, mezcla a mono y remuestreo |
| `crates/dicta-adapters/src/clipboard.rs` | `ClipboardInserter` y sus traits internos |
| `crates/dicta-adapters/src/storage.rs` | Repositorios JSON y sus DTOs |
| `crates/dicta-adapters/tests/` | Pruebas de cada módulo y la carpeta `fixtures/` |
| `crates/dicta-cli/src/lib.rs` y `src/main.rs` | CLI de medición |
| `crates/dicta-cli/tests/` | Pruebas de la lógica de la CLI |
| `apps/desktop/src-tauri/src/hotkey.rs` | `TauriHotkeyListener` y `RepeatFilter` |
| `apps/desktop/src-tauri/src/events.rs` | `TauriSessionObserver` y los payloads de los eventos |
| `apps/desktop/src-tauri/src/main.rs` | Raíz de composición |
| `.github/workflows/latency.yml` | Puerta de latencia en `windows-latest` |

**Dependencias nuevas.** Se usa la versión estable más reciente de cada una, fijada en `Cargo.lock`.

| Crate | Dependencias |
| --- | --- |
| `dicta-adapters` | `whisper-rs`, `cpal`, `rubato`, `arboard`, `enigo`, `serde` (con `derive`) y `serde_json`. De pruebas: `tempfile` y `hound`. |
| `dicta-cli` | `dicta-core`, `dicta-adapters`, `clap` (con `derive`) y `hound` |
| `dicta-desktop` | `dicta-adapters`, `tauri-plugin-global-shortcut` y `serde` (con `derive`) |

**Modelos** (`models.rs`):

```rust
pub const APP_IDENTIFIER: &str = "io.github.jalector.dictame"; // igual que en tauri.conf.json
pub const VAD_MODEL_FILE: &str = "ggml-silero-v6.2.0.bin";
pub fn model_file(choice: ModelChoice) -> &'static str; // Fast: ggml-base-q5_1.bin; Accurate: ggml-small-q5_1.bin
pub fn models_dir(data_dir: &Path) -> PathBuf;          // {data_dir}/models
pub fn default_data_dir() -> Option<PathBuf>;           // %APPDATA%\{APP_IDENTIFIER} o ~/Library/Application Support/{APP_IDENTIFIER}
```

- `main.rs` usa la carpeta de datos que da Tauri. La CLI y las pruebas manuales usan `default_data_dir()`.
- Una prueba comprueba que `APP_IDENTIFIER` coincide con el `identifier` de `tauri.conf.json`.

| Archivo | URL de descarga | Bytes | SHA-256 |
| --- | --- | --- | --- |
| `ggml-base-q5_1.bin` | `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin` | 59 707 625 | `422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898` |
| `ggml-small-q5_1.bin` | `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin` | 190 085 487 | `ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb` |
| `ggml-silero-v6.2.0.bin` | `https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin` | 885 098 | `2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987` |

En M3 la persona baja los modelos a mano a `{data_dir}/models/` con los comandos del README. M4 los descarga desde la app (RF-08).

**Voz a texto** (`whisper.rs`):

```rust
pub struct WhisperConfig { pub model: PathBuf, pub vad_model: PathBuf, pub threads: usize }
pub struct WhisperTranscriber { /* contexto y estado de whisper.cpp */ }
impl WhisperTranscriber { pub fn new(config: WhisperConfig) -> Result<Self, CoreError>; }
impl Transcriber for WhisperTranscriber { /* … */ }

pub struct Segment { pub text: String, pub no_speech_prob: f32 }
pub const NO_SPEECH_THRESHOLD: f32 = 0.6;
pub const HALLUCINATIONS: &[&str] = &[/* frases que Whisper inventa en silencio */];
pub fn keep_confident(segments: &[Segment]) -> String;
pub fn default_threads() -> usize; // núcleos disponibles, de 1 a 8
```

- `new` carga el modelo y crea un estado de whisper.cpp una sola vez. `transcribe` reutiliza ese estado detrás de un `Mutex`. Cargar el modelo no cuenta en la latencia.
- Si falta un archivo, `new` devuelve `CoreError::Transcription("no se encontró el archivo {ruta}")`.
- Parámetros de whisper.cpp:
  - Búsqueda greedy con `best_of` 1, idioma `es`, sin traducir y sin marcas de tiempo.
  - `suppress_blank` y `suppress_nst` activos.
  - El `initial_prompt` que manda la sesión.
  - VAD activo con `VAD_MODEL_FILE` y los parámetros por defecto de whisper.cpp.
- Solo CPU: sin las features `cuda`, `vulkan`, `metal` ni `coreml`.
- `keep_confident` descarta un segmento en tres casos:
  - Su `no_speech_prob` es mayor que `NO_SPEECH_THRESHOLD`.
  - Su texto normalizado es igual a una frase de `HALLUCINATIONS`, también normalizada.
  - Su texto, sin espacios en los extremos, va entre corchetes o entre paréntesis, como `[Música]` o `(risas)`.
- Normalizar es pasar a minúsculas, quitar lo que no sea letra, número o espacio, y juntar los espacios repetidos.
- `keep_confident` une los segmentos que quedan, en orden. Si no queda ninguno, devuelve texto vacío y la sesión avisa `NoSpeech`.
- `HALLUCINATIONS` contiene estas seis frases:
  - "Subtítulos realizados por la comunidad de Amara.org"
  - "Subtítulos por la comunidad de Amara.org"
  - "Gracias por ver"
  - "Gracias por ver el video"
  - "Suscríbete"
  - "Suscríbete al canal"

**Micrófono** (`audio.rs`):

```rust
pub struct CpalAudioSource { /* nombre del micrófono e hilo de grabación */ }
impl CpalAudioSource { pub fn new(microphone: Option<String>) -> Self; }
impl AudioSource for CpalAudioSource { /* … */ }

pub fn to_mono(interleaved: &[f32], channels: u16) -> Vec<f32>;
pub fn resample_to_16k(samples: &[f32], from_rate: u32) -> Result<Vec<f32>, CoreError>;
```

- `start` busca el micrófono por nombre exacto. Si `microphone` es `None` o no lo encuentra, usa el predeterminado del sistema. Si no hay ninguno, devuelve `CoreError::Audio`.
- `start` abre el stream de cpal en un hilo propio, porque `cpal::Stream` no es `Send` (ADR 0010). Espera a que el stream abra y devuelve su error si falla.
- El callback convierte cada muestra a `f32` y mezcla los canales a mono promediándolos.
- `stop` cierra el stream, espera al hilo y remuestrea a 16 kHz con rubato. Si el stream reportó un error, `stop` devuelve `CoreError::Audio`.
- El micrófono solo está abierto entre `start` y `stop`.
- El audio vive en memoria y nunca se escribe en disco (RNF-03).

**Pegado** (`clipboard.rs`):

```rust
pub enum ClipboardContent {
    Text(String),
    Image { width: usize, height: usize, rgba: Vec<u8> },
    Empty,
}

pub trait ClipboardBackend: Send {
    fn read(&self) -> ClipboardContent;
    fn write(&self, content: &ClipboardContent) -> Result<(), CoreError>; // Empty vacía el portapapeles
}

pub trait PasteKeys: Send {
    fn send_paste(&self) -> Result<(), CoreError>; // Ctrl+V en Windows, Cmd+V en macOS
}

pub struct ClipboardInserter<C: ClipboardBackend, K: PasteKeys> { /* clipboard, keys, restore_delay */ }
impl<C: ClipboardBackend, K: PasteKeys> ClipboardInserter<C, K> {
    pub fn new(clipboard: C, keys: K, restore_delay: Duration) -> Self;
}
pub const RESTORE_DELAY: Duration = Duration::from_millis(250);
pub fn system_inserter() -> ClipboardInserter<ArboardClipboard, EnigoKeys>; // usa RESTORE_DELAY
```

`insert(text)` sigue este orden:

1. Lee lo que hay en el portapapeles: texto, imagen o nada (`Empty`).
2. Escribe `text`. Si falla, devuelve `CoreError::Insertion`; el texto ya está en el historial.
3. Envía Ctrl+V. Si falla, devuelve `CoreError::Insertion` y no restaura: el texto queda en el portapapeles (RNF-08).
4. Espera `restore_delay`, para que la app de destino alcance a leer el portapapeles.
5. Escribe lo que había. Con `Empty`, vacía el portapapeles. Si restaurar falla, `insert` devuelve `Ok`, porque el texto ya se pegó.

- `ArboardClipboard` y `EnigoKeys` crean su `arboard::Clipboard` y su `enigo::Enigo` en cada llamada. Así los dos son `Send`.
- El texto dictado se copia de forma normal. Windows lo guarda en su historial del portapapeles (Win+V) si la persona lo tiene activo.

**Ajustes e historial** (`storage.rs`):

```rust
pub struct JsonSettingsRepository { /* {data_dir}/settings.json */ }
pub struct JsonHistoryRepository { /* {data_dir}/history.json */ }
impl JsonSettingsRepository { pub fn new(data_dir: &Path) -> Self; }
impl JsonHistoryRepository { pub fn new(data_dir: &Path) -> Self; }
pub const HISTORY_LIMIT: usize = 20;
pub const FORMAT_VERSION: u32 = 1;
```

`settings.json`:

```json
{
  "version": 1,
  "hotkey": "Ctrl+Alt+Space",
  "mode": "hold",
  "microphone": null,
  "model": "fast",
  "dictionary": [{ "from": "punto y aparte", "to": "\n" }]
}
```

`history.json`, con la entrada más reciente primero:

```json
{
  "version": 1,
  "entries": [{ "text": "Hola, mundo.", "createdAt": 1797379200000 }]
}
```

- Los DTOs viven en `storage.rs` y convierten desde y hacia los modelos de `dicta-core`. Los modelos del núcleo no llevan serde.
- `mode` es `"hold"` o `"toggle"`, y `model` es `"fast"` o `"accurate"`.
- `createdAt` son milisegundos desde el 1 de enero de 1970 (UTC).
- Un campo que falta toma su valor de `Settings::default()`. Los campos desconocidos se ignoran.
- Si el archivo no existe, `load` devuelve `Settings::default()` y `recent` devuelve una lista vacía.
- Un archivo está dañado si su JSON es inválido, si tiene valores inválidos o si su `version` no es 1.
- Un archivo dañado se renombra a `settings.json.danado` o `history.json.danado`, sobrescribiendo uno anterior. Después se sigue con los valores por defecto o con el historial vacío.
- Cada escritura va primero a `{archivo}.tmp` y después se renombra sobre el archivo, para no dejarlo a medias.
- `save` y `append` crean la carpeta de datos si no existe.
- `append` pone la entrada al principio y conserva las `HISTORY_LIMIT` más recientes. `recent(limit)` devuelve las primeras `limit`.

**Atajo global** (`src-tauri/src/hotkey.rs`):

```rust
pub struct TauriHotkeyListener { /* AppHandle */ }
pub fn to_plugin_shortcut(hotkey: &Hotkey) -> Result<Shortcut, CoreError>; // "Ctrl+Alt+Space" → Control+Alt+Space
pub struct RepeatFilter { /* pressed: AtomicBool */ }
impl RepeatFilter { pub fn accept(&self, event: HotkeyEvent) -> bool; }
```

- `to_plugin_shortcut` acepta los modificadores `Ctrl`, `Alt`, `Shift` y `Win`, y una tecla final. Si no entiende el texto, devuelve `CoreError::Hotkey`.
- `RepeatFilter` deja pasar un `Pressed` solo si el atajo estaba suelto, y un `Released` solo si estaba presionado. Así cumple el contrato de `HotkeyListener`: un solo `Pressed` por pulsación física.
- `register` registra el atajo en el plugin. Si otra app lo tiene ocupado, devuelve `CoreError::Hotkey`.

**Eventos de la sesión** (`src-tauri/src/events.rs`):

```rust
pub const STATE_CHANGED: &str = "session:state-changed";
pub const HISTORY_ADDED: &str = "session:history-added";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatePayload { pub state: &'static str, pub error: Option<&'static str> }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPayload { pub text: String, pub created_at: u64 } // ms desde 1970

pub struct TauriSessionObserver { /* AppHandle */ }
```

| `SessionState` | `state` | `error` |
| --- | --- | --- |
| `Idle` | `"idle"` | `null` |
| `Recording` | `"recording"` | `null` |
| `Transcribing` | `"transcribing"` | `null` |
| `Inserting` | `"inserting"` | `null` |
| `Paused` | `"paused"` | `null` |
| `Error(Microphone)` | `"error"` | `"microphone"` |
| `Error(NoSpeech)` | `"error"` | `"noSpeech"` |
| `Error(Transcription)` | `"error"` | `"transcription"` |
| `Error(Paste)` | `"error"` | `"paste"` |

- `notify` emite el evento a todas las ventanas con `AppHandle::emit` y no bloquea.
- En las compilaciones de depuración, también escribe cada evento en stderr. Por ejemplo: `dicta-me: session:state-changed {"state":"recording","error":null}`.

**Raíz de composición** (`main.rs`). Registra el plugin `tauri-plugin-global-shortcut` y, en `setup`:

1. Toma la carpeta de datos de Tauri (`app_data_dir`) y crea `models/`.
2. Lee los ajustes con `JsonSettingsRepository`, para saber el micrófono y el modelo.
3. Si falta el modelo o el VAD, escribe en stderr `dicta-me: falta el modelo de voz {ruta}. Descárgalo como indica la sección «Modelos» del README.` y sigue sin dictado.
4. Crea los adaptadores reales y arranca `DictationSession` con `SessionConfig::default()`.
5. Si algo falla, escribe en stderr `dicta-me: no se pudo iniciar el dictado. {error}` y sigue sin dictado.
6. Si la sesión arranca, la guarda en el estado de Tauri con `manage`.

La ventana provisional y el comando `core_version` no cambian.

**CLI** (`crates/dicta-cli`):

```
dicta-cli bench --audio <wav> [--runs 5] [--model <ruta>] [--vad-model <ruta>] [--threads N]
                [--expect "<frase>"] [--no-paste] [--summary <archivo>]
dicta-cli dictate [--seconds 10] [--countdown 3] [--model <ruta>] [--vad-model <ruta>] [--threads N]
```

- Las dos órdenes arman una `DictationSession` real con `WhisperTranscriber` y `system_inserter()`.
- El atajo es simulado: la CLI guarda el callback y envía `Pressed` y `Released`.
- Los ajustes son `Settings::default()` y el historial vive en memoria, con repositorios propios de la CLI.
- Por defecto, `--model` y `--vad-model` apuntan al modelo rápido y al VAD en `default_data_dir()/models/`, y `--threads` vale `default_threads()`.
- La CLI imprime las rutas de los modelos que usa y cuánto tardó en cargarlos.
- `bench` lee un WAV de 16 kHz mono con hound. Si tiene otro formato, termina con un error. Su `AudioSource` devuelve ese audio en `stop`.
- `bench` hace una corrida de calentamiento que no cuenta y luego las `--runs` corridas.
- `--no-paste` cambia el pegado por uno que no hace nada, para medir en local sin pegar en la terminal.
- `dictate` cuenta hacia atrás `--countdown` segundos, para que la persona cambie a la ventana donde quiere el texto. Después graba `--seconds` con el micrófono real, transcribe y pega ahí.
- La latencia de una corrida va desde enviar `Released` hasta recibir `StateChanged(Idle)`. Los eventos de la sesión la dividen en tres fases:

| Fase | Desde | Hasta |
| --- | --- | --- |
| Detener | `Released` | `StateChanged(Transcribing)` |
| Transcribir | `StateChanged(Transcribing)` | `StateChanged(Inserting)` |
| Pegar | `StateChanged(Inserting)` | `StateChanged(Idle)` |

- `bench` imprime una tabla con cada corrida y sus fases, la mediana y el texto transcrito. Con `--summary`, agrega la misma tabla en Markdown al final del archivo.
- `bench` termina con código 1 en cualquiera de estos casos:
  - La mediana pasa de 3.00 s.
  - Una corrida no termina en `Idle`.
  - El texto transcrito queda vacío.
  - Con `--expect`, el texto no contiene la frase, sin distinguir mayúsculas ni signos de puntuación.
- La CLI nunca escribe audio en disco. Sus mensajes están en español.

**Audio fijo** (`crates/dicta-adapters/tests/fixtures/`):

- `quijote-10s.wav`: 10 s de una lectura en español de *Don Quijote de la Mancha* en LibriVox, capítulo 1, desde "En un lugar de la Mancha". WAV de 16 kHz, mono y 16 bits (unos 320 KB).
- `README.md`: libro, lector, URL de LibriVox, segundo de inicio, licencia (dominio público), texto esperado y el comando de ffmpeg que generó el WAV.

**Workflow de latencia** (`.github/workflows/latency.yml`):

- Se lanza a mano (`workflow_dispatch`). También corre en cada `pull_request` hacia `master` que cambia `crates/dicta-adapters/**`, `crates/dicta-cli/**`, `Cargo.lock` o el propio workflow.
- Tiene un solo job, `latency (windows-latest)`. No es un check obligatorio en la protección de `master`.
- Pasos, en orden:
  1. Checkout, Rust según `rust-toolchain.toml` y caché de Rust.
  2. Caché de los modelos, con una clave que incluye sus SHA-256.
  3. Si no están en caché, descarga de `ggml-base-q5_1.bin` y `ggml-silero-v6.2.0.bin`.
  4. Comprobación del SHA-256 de los dos archivos.
  5. `cargo run --release -p dicta-cli -- bench` con el audio fijo, `--runs 5`, `--expect "en un lugar de la mancha"` y `--summary "$GITHUB_STEP_SUMMARY"`.
- No usa `--no-paste`: la medición incluye el pegado.

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-03-adaptadores-de-windows` y un solo PR hacia `master`. Cada paso es un commit con Conventional Commits en español y los IDs que cubre, por ejemplo `feat(adapters): transcripción con whisper.cpp y VAD [RF-03]`. Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `cargo deny check`.

**Antes del paso 1.** La persona instala:

- CMake: `winget install Kitware.CMake`.
- ffmpeg, solo para preparar el audio fijo: `winget install Gyan.FFmpeg`.

Claude comprueba que `cmake --version` y `ffmpeg -version` responden.

**Pasos:**

1. **Compilar whisper.cpp.**
   - Crear `.cargo/config.toml` con `WHISPER_DONT_GENERATE_BINDINGS = "1"` en `[env]`.
   - Agregar `whisper-rs` a `dicta-adapters`.
   - En el `Cargo.toml` raíz, agregar `opt-level = 3` para `whisper-rs` y `whisper-rs-sys` en `[profile.dev.package]`.
   - Agregar `Unlicense` a las licencias de `deny.toml`, con un comentario que nombra a whisper-rs.
   - En el README, agregar CMake a los prerrequisitos de Windows (`winget install Kitware.CMake`) y de macOS (`brew install cmake`), y `cmake --version` a "Comprobar la instalación".
   - Crear `docs/adr/0012-compilacion-de-whisper-cpp.md`.

   Verificación: `cargo build -p dicta-adapters` compila whisper.cpp en esta PC sin LLVM, y `cargo deny check` pasa. Al subir la rama y abrir el PR como borrador hacia `master`, `ci (windows-latest)` y `ci (macos-latest)` quedan en verde.
2. **Modelos y voz a texto.**
   - Crear `models.rs` y `whisper.rs` según la sección 3. Borrar `use dicta_core as _;` de `lib.rs`.
   - En el README, crear la sección "Modelos": carpeta, URLs, SHA-256 y comandos de PowerShell y de macOS para bajar los archivos y comprobar su hash.
   - Claude baja el modelo rápido y el VAD a `default_data_dir()/models/` con esos comandos y comprueba su SHA-256.
   - Crear `quijote-10s.wav` y su `README.md` en `crates/dicta-adapters/tests/fixtures/`.
   - En la especificación:
     - Sección 3: fila del VAD en la tabla de modelos, y RF-08 también descarga el VAD.
     - Sección 7: la fila "Detección de voz" nombra Silero y su archivo.
   - Crear `docs/adr/0013-audio-y-transcripcion.md` con la parte de transcripción.

   Pruebas en `crates/dicta-adapters/tests/whisper.rs` y `tests/models.rs`:
   - `rf03_drops_segments_without_speech`
   - `rf03_drops_known_hallucinations`
   - `rf03_drops_bracketed_annotations`
   - `rf03_keeps_confident_segments_in_order`
   - `rf03_returns_empty_text_when_nothing_is_confident`
   - `rf03_default_threads_between_1_and_8`
   - `rf03_fails_when_model_file_is_missing`
   - `rf07_model_files_match_model_choice`
   - `rf03_app_identifier_matches_tauri_config`
   - `rf03_transcribes_spanish_fixture`, con `#[ignore]` porque necesita el modelo: el texto contiene "en un lugar de la mancha".

   Verificación: `cargo test -p dicta-adapters` pasa, y `cargo test -p dicta-adapters -- --ignored rf03_transcribes_spanish_fixture` pasa en esta PC.
3. **Micrófono.**
   - Crear `audio.rs` según la sección 3.
   - Completar el ADR 0013 con la parte de audio: micrófono abierto solo al grabar, micrófono predeterminado si falta el elegido, y remuestreo con rubato.

   Pruebas en `crates/dicta-adapters/tests/audio.rs`:
   - `rf02_mixes_stereo_to_mono`
   - `rf02_resamples_48k_to_16k`: 1 s a 48 kHz da 16 000 muestras, con 1 % de tolerancia.
   - `rf02_resamples_44_1k_to_16k`
   - `rf02_keeps_16k_audio_unchanged`
   - `rf02_records_from_default_microphone`, con `#[ignore]` porque necesita micrófono: graba 1 s y devuelve unas 16 000 muestras.

   Verificación: `cargo test -p dicta-adapters` pasa, y la prueba del micrófono pasa con `--ignored` en esta PC.
4. **Pegado.**
   - Crear `clipboard.rs` según la sección 3.
   - En `deny.toml`, agregar `{ crate = "arboard", wrappers = ["dicta-adapters"] }`.
   - En `CLAUDE.md`, el portapapeles pasa a `dicta-adapters` con arboard, y arboard se suma a los crates de plataforma que `dicta-core` no puede usar.
   - En la especificación:
     - Diagrama 6.1: el adaptador de pegado dice "Portapapeles con arboard + Ctrl+V con enigo".
     - Sección 7: la fila "Inserción de texto" dice arboard + enigo.
     - Sección 8: arboard entre los crates de plataforma.
   - Crear `docs/adr/0014-portapapeles-con-arboard.md`.

   Pruebas en `crates/dicta-adapters/tests/clipboard.rs`, con dobles de `ClipboardBackend` y `PasteKeys` que registran el orden de las llamadas:
   - `rf04_pastes_text_then_restores_previous_text`
   - `rf04_restores_previous_image`
   - `rf04_clears_clipboard_when_it_was_empty`
   - `rf04_waits_restore_delay_before_restoring`
   - `rf04_restore_failure_does_not_fail_insert`
   - `rnf08_keeps_text_in_clipboard_when_paste_fails`
   - `rnf08_reports_error_when_clipboard_write_fails`
   - `rf04_system_clipboard_round_trip`, con `#[ignore]` porque necesita escritorio: usa `ArboardClipboard` real y un `PasteKeys` que no hace nada, y comprueba que vuelve el texto que había.

   Verificación: `cargo test -p dicta-adapters` pasa, `cargo deny check` pasa, y la prueba del portapapeles real pasa con `--ignored` en esta PC.
5. **Ajustes e historial.**
   - Crear `storage.rs` según la sección 3, con `serde` y `serde_json`, y `tempfile` en las dependencias de pruebas.
   - Crear `docs/adr/0015-archivos-json.md`.

   Pruebas en `crates/dicta-adapters/tests/storage.rs`, cada una en una carpeta temporal:
   - `rf07_loads_defaults_when_file_is_missing`
   - `rf07_saves_and_loads_settings`
   - `rf07_missing_fields_take_defaults`
   - `rf07_renames_damaged_settings_and_uses_defaults`
   - `rf07_unknown_version_counts_as_damaged`
   - `rf09_returns_empty_history_when_file_is_missing`
   - `rf09_recent_returns_newest_first`
   - `rf09_keeps_only_20_most_recent_entries`
   - `rf09_history_survives_reopen`
   - `rf09_renames_damaged_history_and_starts_empty`
   - `rnf03_history_entries_contain_only_text_and_date`

   Verificación: `cargo test -p dicta-adapters` pasa.
6. **CLI.**
   - Crear `crates/dicta-cli` con `src/lib.rs` (lógica pura) y `src/main.rs` (argumentos con clap), según la sección 3. Sumarlo a los miembros del workspace.
   - En la especificación:
     - Sección 6.5: `dicta-cli/` en la estructura.
     - Sección 6.1: una línea bajo el diagrama dice que `dicta-cli` es una segunda raíz de composición, solo para medir.
     - Sección 9: el contenido de M3 nombra la CLI `dicta-cli`.
   - En `CLAUDE.md` y el README:
     - El stack nombra `crates/dicta-cli`.
     - Los comandos suman `cargo run --release -p dicta-cli -- bench --audio crates/dicta-adapters/tests/fixtures/quijote-10s.wav --no-paste`, `cargo run --release -p dicta-cli -- dictate` y `cargo test -p dicta-adapters -- --ignored`.
   - Crear `docs/adr/0016-puerta-de-latencia-en-la-ci.md` con la CLI, el audio fijo y el criterio de la mediana.

   Pruebas en `crates/dicta-cli/tests/`:
   - `rnf01_median_of_odd_and_even_runs`
   - `rnf01_gate_passes_at_exactly_three_seconds`
   - `rnf01_gate_fails_above_three_seconds`
   - `rnf01_splits_latency_into_phases`
   - `rnf01_expect_ignores_case_and_punctuation`
   - `rnf01_reads_16k_mono_wav`
   - `rnf01_rejects_wav_that_is_not_16k_mono`

   Verificación:
   - `cargo run --release -p dicta-cli -- bench --audio crates/dicta-adapters/tests/fixtures/quijote-10s.wav --no-paste --expect "en un lugar de la mancha"` termina con código 0 en esta PC.
   - `cargo run --release -p dicta-cli -- dictate` pega en Bloc de notas la frase dictada.
7. **Workflow de latencia.**
   - Crear `.github/workflows/latency.yml` según la sección 3.
   - En la sección 9 de la especificación, el "Termina cuando" de M3 dice: "La CLI cumple la puerta de latencia en el workflow `latency (windows-latest)`: mediana de 5 corridas de 3 s o menos".
   - Completar el ADR 0016 con el workflow y la mediana medida.

   Verificación: el job `latency (windows-latest)` corre en el PR y termina en verde, y su resumen muestra una mediana de 3.00 s o menos. **Esta es la puerta de latencia.** Si no pasa, se optimiza antes del paso 8 (sección 7).
8. **Atajo global.**
   - Agregar `tauri-plugin-global-shortcut` a `dicta-desktop`, y a los `wrappers` de `tauri` en `deny.toml`.
   - Crear `hotkey.rs` según la sección 3.

   Pruebas dentro de `hotkey.rs`, en `#[cfg(test)] mod tests`, porque `src-tauri` es un binario sin `lib.rs`:
   - `rf01_translates_default_hotkey`
   - `rf01_rejects_unknown_key`
   - `rf01_filters_key_autorepeat`
   - `rf01_ignores_release_without_press`

   Verificación: `cargo test -p dicta-desktop` y `cargo deny check` pasan.
9. **Eventos y raíz de composición.**
   - Agregar `dicta-adapters` y `serde` a `dicta-desktop`.
   - Crear `events.rs` y completar la raíz de composición en `main.rs`, según la sección 3.
   - Crear `docs/adr/0017-eventos-de-la-sesion.md`.

   Pruebas dentro de `events.rs`:
   - `rf05_maps_every_state_to_its_payload`: recorre las nueve filas de la tabla.
   - `rf09_maps_history_entry_to_payload`

   Verificación a mano en esta PC con `pnpm --dir apps/desktop tauri dev`: se cumplen los criterios de aceptación de la app (sección 5). `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde. El PR sale de borrador.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

**Compilación y dependencias:**

- [x] `README.md` lista CMake en los prerrequisitos de Windows y de macOS.
- [x] La sección "Modelos" del README da la carpeta, las URLs y el SHA-256 de los tres archivos.
- [x] `.cargo/config.toml` define `WHISPER_DONT_GENERATE_BINDINGS`, y el workspace compila en esta PC sin LLVM instalado.
- [x] `crates/dicta-core/Cargo.toml` sigue sin dependencias, y `cargo deny check` pasa.
- [x] `deny.toml` permite `Unlicense`, prohíbe `arboard` fuera de `dicta-adapters` y suma `tauri-plugin-global-shortcut` a los `wrappers` de `tauri`.
- [x] `crates/dicta-adapters/src/lib.rs` ya no contiene `use dicta_core as _;`.

**Pruebas y puerta de latencia:**

- [x] Ni `crates/dicta-adapters/src/audio.rs` ni `crates/dicta-cli/src/` contienen `File::create`, `fs::write` ni `WavWriter`.
- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] `cargo test -p dicta-adapters -- --ignored` pasa en esta PC, con los modelos descargados, un micrófono conectado y la sesión de escritorio abierta.
- [x] `cargo run --release -p dicta-cli -- bench --audio crates/dicta-adapters/tests/fixtures/quijote-10s.wav --no-paste --expect "en un lugar de la mancha"` termina con código 0 en esta PC.
- [x] `cargo run --release -p dicta-cli -- dictate` pega en Bloc de notas la frase dictada e imprime la latencia de cada fase.
- [x] El job `latency (windows-latest)` corre en el PR de M3 y termina en verde. Su resumen muestra una mediana de 5 corridas de 3.00 s o menos (puerta de latencia, RNF-01).
- [x] `ci (windows-latest)` y `ci (macos-latest)` quedan en verde en el PR de M3.

**App en Windows (con `pnpm --dir apps/desktop tauri dev`):**

- [x] Mantener Ctrl+Alt+Espacio, decir una frase y soltar pega el texto en Bloc de notas y en Chrome.
- [x] Después de un dictado, Ctrl+V pega lo que estaba en el portapapeles antes del dictado.
- [x] Mantener el atajo 5 s produce un solo `recording` en la consola.
- [x] Con `"mode": "toggle"` en `settings.json` y la app reiniciada, una pulsación empieza a grabar y la siguiente transcribe.
- [x] Con el Wi-Fi apagado, el dictado funciona igual (RNF-04).
- [x] Con el modelo renombrado, la consola muestra `dicta-me: falta el modelo de voz …` y la ventana provisional sigue abierta.
- [x] Con `settings.json` dañado, la app lo renombra a `settings.json.danado` y dicta con los valores por defecto.
- [x] `history.json` guarda como máximo 20 textos dictados, cada uno solo con `text` y `createdAt`.
- [x] En modo dev, la consola muestra cada evento `session:state-changed` y `session:history-added` con su payload.

**Documentación y PR:**

- [x] `docs/especificacion.md` refleja este spec en estas secciones:
  - 3: modelo del VAD y RF-08.
  - 6.1: portapapeles con arboard y `dicta-cli`.
  - 6.5: `dicta-cli`.
  - 7: detección de voz e inserción de texto.
  - 8: arboard entre los crates de plataforma.
  - 9: fila de M3.
- [x] `CLAUDE.md` pone el portapapeles en `dicta-adapters` con arboard, nombra `dicta-cli` y lista los comandos de la CLI y de las pruebas con `--ignored`.
- [x] `docs/adr/` contiene los ADR `0012` a `0017`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] El PR de M3 sale de la rama `spec-03-adaptadores-de-windows` y usa la plantilla.
- [x] El PR cita RF-01, RF-02, RF-03, RF-04, RNF-01, RNF-03, RNF-04 y RNF-08.

## 6. Decisiones

- **Sí:** un solo spec para todo M3, por decisión de la persona. El plan lo reparte en nueve pasos, cada uno con su commit.
- **No:** dividir M3 en dos specs (voz y pegado con la CLI; atajo, JSON y raíz de composición). Era la recomendación por tamaño.
- **Sí:** la puerta de latencia se mide en la CI, en un runner `windows-latest` de 4 vCPU sin GPU (ADR 0016). Es reproducible y deja evidencia en cada PR que toca el audio o la voz.
- **No:** medir en esta PC con 4 hilos. El Ryzen 7 5800X es más rápido por núcleo que una laptop y daría un número optimista.
- **No:** medir solo en una laptop real. No se repite sola.
- **Sí:** aprueba la mediana de 5 corridas, después de una de calentamiento, si es de 3 s o menos. Elegido por la persona: tolera el ruido del runner compartido.
- **No:** exigir que las 5 corridas queden en 3 s o menos. Una corrida lenta por ruido del runner tumbaría la puerta.
- **Sí:** la latencia va de `Released` a `Idle`. Incluye detener, transcribir, aplicar el diccionario, guardar en el historial y pegar con su espera.
- **Sí:** cargar el modelo no cuenta en la latencia. Ocurre una sola vez, al arrancar.
- **Sí:** audio fijo de LibriVox, *Don Quijote*, capítulo 1. Es voz humana, de dominio público, con un texto esperado conocido.
- **No:** voz sintética de Windows, porque el audio es demasiado limpio y la licencia de la voz no es clara.
- **No:** la voz de la persona, porque quedaría pública en el repositorio.
- **Sí:** el audio fijo vive en el repositorio. RNF-03 protege el audio de los dictados; este es un archivo de prueba de dominio público.
- **Sí:** crate nuevo `crates/dicta-cli`, con `lib.rs` y `main.rs`. Su lógica pura se prueba en `tests/`, y `dicta-adapters` sigue siendo solo una librería.
- **No:** binario dentro de `dicta-adapters` ni ejemplo de cargo.
- **Sí:** la CLI usa una `DictationSession` real con un atajo simulado. Mide el mismo camino que la app.
- **No:** llamar a los adaptadores uno por uno. No mediría la sesión ni sus hilos.
- **Sí:** `dictate` con cuenta regresiva y duración fija. Da tiempo de cambiar a Bloc de notas y no necesita el atajo global.
- **No:** Enter para empezar y parar. El texto se pegaría en la propia terminal.
- **Sí:** el workflow de latencia corre a mano y en los PR que tocan `dicta-adapters`, `dicta-cli`, `Cargo.lock` o el workflow. No es un check obligatorio.
- **No:** correrlo en cada PR como check obligatorio. Cambiaría el ADR 0006 y alargaría los PR de la interfaz.
- **Sí:** arboard en `dicta-adapters` (ADR 0014). Es la librería que usa el plugin de portapapeles de Tauri, y deja que la CLI pegue sin Tauri. Corrige la sección 7 y `CLAUDE.md`.
- **No:** el plugin de portapapeles de Tauri. Obligaría a una CLI que no pega o a una CLI que arranca Tauri.
- **Sí:** se restauran el texto y la imagen, lo que arboard sabe leer. Cubre casi todos los casos.
- **No:** restaurar solo texto, porque una imagen copiada se perdería al dictar.
- **No:** restaurar todos los formatos con la API de Win32. Es código solo de Windows.
- **Sí:** si no había texto ni imagen, el portapapeles queda vacío después de pegar.
- **Sí:** si falla Ctrl+V, no se restaura y el texto queda en el portapapeles (RNF-08).
- **Sí:** si falla la restauración, `insert` devuelve `Ok`. El dictado ya se pegó, y perder el portapapeles anterior es menos grave que marcar un error.
- **Sí:** espera de 250 ms antes de restaurar, dentro de `insert` y dentro de la latencia. Las apps leen el portapapeles un poco después de recibir Ctrl+V.
- **Sí:** el texto dictado se copia de forma normal y aparece en Win+V. Decisión de la persona.
- **No:** excluir el texto dictado del historial y de la nube del portapapeles de Windows.
- **Sí:** traits internos `ClipboardBackend` y `PasteKeys`. El orden de pegar y restaurar se prueba en la CI sin escritorio.
- **No:** tecleo simulado como método alterno en M3. Ningún RF lo pide y `Settings` no tiene dónde elegirlo.
- **Sí:** VAD Silero de whisper.cpp con `ggml-silero-v6.2.0.bin` (ADR 0013). Es el VAD que pide la especificación, en la versión más reciente del repositorio `ggml-org/whisper-vad`.
- **No:** un VAD propio por energía, ni M3 sin VAD.
- **Sí:** se descartan los segmentos con `no_speech_prob` mayor que 0.6, las frases inventadas conocidas y las anotaciones entre corchetes o paréntesis.
- **No:** usar solo el umbral de `no_speech`. Se colarían las frases típicas de Amara.org.
- **Sí:** el modelo se carga una vez, al crear el adaptador.
- **Sí:** tantos hilos como núcleos disponibles, de 1 a 8. En el runner son 4. whisper.cpp casi no gana velocidad con más de 8 hilos.
- **Sí:** solo CPU en M3. La especificación pide CPU en Windows, y la GPU llega con macOS o en otro spec.
- **Sí:** el micrófono solo está abierto entre `start` y `stop`. El icono de micrófono de Windows solo aparece al dictar, y no se gasta CPU en reposo (RNF-05).
- **No:** dejar el micrófono siempre abierto. Parece espía y gasta CPU en reposo.
- **Sí:** si el micrófono de los ajustes no existe, se usa el predeterminado.
- **No:** fallar con un error de micrófono. Un dictado se perdería por desconectar una diadema.
- **Sí:** mezcla a mono en el callback y remuestreo con rubato al detener. 5 minutos a 48 kHz mono ocupan unos 58 MB de memoria; en estéreo serían el doble.
- **No:** un remuestreo lineal propio. Sin filtro, mete aliasing.
- **Sí:** `WHISPER_DONT_GENERATE_BINDINGS` (ADR 0012). whisper-rs-sys trae bindings hechos para la versión de whisper.cpp que incluye, así que basta CMake y no hace falta LLVM.
- **Sí:** `opt-level = 3` para `whisper-rs` y `whisper-rs-sys` en el perfil dev. Sin él, cmake compila whisper.cpp en Debug y `tauri dev` transcribe varias veces más lento.
- **Sí:** CMake lo instala la persona, como los demás prerrequisitos.
- **Sí:** DTOs con serde en `dicta-adapters` (ADR 0015). `dicta-core` sigue sin dependencias, y el formato del archivo puede cambiar sin tocar el dominio.
- **No:** `derive` de serde en los modelos del núcleo, como anotaba SPEC 02.
- **Sí:** campo `version`, y un archivo dañado se renombra a `.danado` y la app sigue con los valores por defecto. La app arranca y el archivo queda para revisarlo.
- **Sí:** el sufijo `.danado` lo eligió la persona. Es un nombre de archivo que ve el usuario, no un identificador de código.
- **No:** fallar sin arrancar la sesión, ni sobrescribir el archivo dañado en silencio.
- **Sí:** escritura atómica con un archivo temporal y un renombre.
- **Sí:** fechas en milisegundos desde 1970. No necesitan un crate de fechas, y JavaScript las convierte con `new Date(ms)`.
- **Sí:** el historial guarda la entrada más reciente primero.
- **Sí:** en M3 los modelos se bajan a mano con los comandos del README. M4 implementa RF-08 completo.
- **No:** un subcomando de descarga en la CLI ni scripts. Sería código que M4 reemplaza.
- **Sí:** eventos de Tauri desde M3, con un contrato fijo (ADR 0017). M4 solo los escucha.
- **No:** solo mensajes en la consola en M3, con los eventos decididos en M4.
- **Sí:** eventos `session:state-changed` y `session:history-added`, con valores en inglés y camelCase. Son identificadores de código; los textos en español los pone la interfaz.
- **Sí:** si falta el modelo o el atajo falla, la app escribe un mensaje en español en stderr y sigue abierta. Los avisos visibles llegan con M4.
- **No:** mostrar el estado en la ventana provisional. Adelantaría interfaz de M4.
- **Sí:** `setup` carga el modelo en el hilo principal. La ventana tarda en aparecer lo que tarda el modelo en cargar, menos de 1 s con el rápido. M4 lo revisa al quitar la ventana provisional.
- **Sí:** el adaptador del atajo filtra la autorrepetición, como pide el contrato de `HotkeyListener`.
- **Sí:** las pruebas de `dicta-adapters` y `dicta-cli` van en `tests/`, como en el núcleo. Las de `src-tauri` van dentro de sus módulos, porque es un binario sin `lib.rs`.
- **Sí:** las pruebas que necesitan micrófono, escritorio o modelos llevan `#[ignore]` con el motivo y se corren a mano.
- **Sí:** `APP_IDENTIFIER` se repite en `dicta-adapters`, con una prueba que lo compara con `tauri.conf.json`. La CLI no corre dentro de Tauri y necesita la misma carpeta de datos.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| La mediana en `windows-latest` pasa de 3 s. | Antes del paso 8 se ajustan los hilos, los parámetros del VAD y el contexto de audio de whisper.cpp, como pide la sección 9. Cada intento y su mediana quedan en el ADR 0016. M4 no empieza hasta pasar. |
| El runner compartido de GitHub da tiempos con ruido. | Una corrida de calentamiento y la mediana de 5. Si la puerta falla por poco, el workflow se lanza otra vez; dos fallos seguidos cuentan como fallo. |
| El runner no tiene sesión de escritorio, y el portapapeles o Ctrl+V fallan en `bench`. | La CLI dice en qué fase falló. En ese caso el workflow usa `--no-paste`, y el ADR 0016 suma a la mediana la fase "Pegar" medida con `dictate` en esta PC. |
| El plugin del atajo no emite `Released` en Windows, o lo emite tarde. | El paso 9 lo prueba a mano. Si falla, M3 se detiene y la persona decide con un ADR nuevo antes de cerrar el spec. |
| Ctrl+V se envía mientras la persona todavía tiene presionado Ctrl o Alt, y la app recibe Ctrl+Alt+V. | En modo mantener, el atajo ya se soltó antes de transcribir. Se prueba a mano en el paso 9. |
| 250 ms no alcanzan en apps lentas (Electron, como Slack), que pegan el contenido anterior. | La espera es una constante. El paso 9 prueba Chrome, y Slack entra en la lista manual de M5. Cambiar la constante es un PR propio. |
| Abrir el micrófono al presionar tarda unos 100 ms y corta el inicio de la primera palabra. | Se revisa a mano en el paso 9. Si pasa, M4 evalúa grabar un poco antes; hoy está fuera de alcance. |
| La lista de frases inventadas borra un dictado real, como "Gracias por ver". | Aceptado: la frase tiene que ser todo el segmento, y es raro dictarla sola. La sesión avisa `NoSpeech`. |
| La carpeta de datos de Tauri y `default_data_dir()` no coinciden. | La prueba `rf03_app_identifier_matches_tauri_config` compara el identificador, y la CLI imprime las rutas que usa. |
| Los bindings incluidos en whisper-rs-sys no coinciden con su whisper.cpp. | Se publican juntos en la misma versión del crate, fijada en `Cargo.lock`. Subir whisper-rs es un PR explícito. |
| whisper.cpp se compila con `GGML_NATIVE` para la CPU de la máquina que compila. | En M3 cada máquina compila y corre lo suyo. M6 compila el instalador en modo portable (fuera de alcance). |
| Compilar whisper.cpp alarga los dos jobs de la CI. | `Swatinem/rust-cache` guarda la compilación. El aumento se anota en el PR. |
| `cpal::Stream`, `arboard::Clipboard` y `enigo::Enigo` pueden no ser `Send`. | El stream vive en su propio hilo (ADR 0010). El portapapeles y el teclado se crean en cada llamada. |
| El atajo Ctrl+Alt+Espacio ya está ocupado por otra app. | `DictationSession::start` devuelve `CoreError::Hotkey` y la consola lo muestra. M4 permite cambiar el atajo y avisa en la interfaz. |

## Lo que **no** está en este spec

- Descarga del modelo desde la app con barra de progreso y SHA-256 (RF-08, M4).
- Píldora, bandeja, ajustes, pausa, primer arranque y avisos visibles (M4).
- Cambiar los ajustes en marcha y volver a registrar el atajo (M4).
- Nivel de audio para la onda de la píldora (M4).
- Tecleo simulado como método alterno, y elegir el método de inserción en los ajustes.
- Excluir el texto dictado de Win+V, y restaurar formatos que no sean texto o imagen.
- GPU (CUDA, Vulkan, Metal, Core ML) y comportamiento propio de macOS.
- Precisión (RNF-02) y recursos (RNF-05) (M5).
- Check de latencia obligatorio en `master`.
- Cobertura de `dicta-adapters`, `dicta-cli` y `dicta-desktop`.
- Compilación portable de whisper.cpp, `[profile.release]` con LTO y `strip`, e iconos propios (M6).
- Micrófono siempre abierto o grabar antes de presionar el atajo.

Cada uno de estos temas, si llega, va en su propio spec.
