# SPEC 06 — M4 · Modelos y primer arranque

> **Estado:** Implementado
> **Depende de:** SPEC 03, SPEC 04, SPEC 05
> **Fecha:** 2026-12-23
> **Requerimientos:** RF-07, RF-08, RNF-03, RNF-04
> **Objetivo:** Descargar los modelos desde la app, cambiar entre rápido y preciso, y guiar el primer arranque hasta el primer dictado.

## 1. Por qué existe este spec

SPEC 05 entregó la ventana de ajustes. Los modelos todavía se bajan a mano con los comandos del README, y el modelo se elige en `settings.json`. Una persona sin conocimientos técnicos no puede usar la app así.

Este es el último de los tres specs de M4. Al terminarlo, RF-05 a RF-11 se pueden probar a mano en Windows, que es el criterio de terminado del módulo.

Hay varios puntos abiertos que este spec cierra:

- La especificación pide la descarga con verificación SHA-256, pero no dice qué pasa si se corta, si se cancela o si el archivo está dañado (ADR 0024).
- Tampoco dice con qué librería se descarga ni en qué parte de la arquitectura vive la red (ADR 0024).
- La sección 5 describe los tres pasos del primer arranque, pero no cuándo aparece, si se puede cerrar ni qué pasa si el atajo está ocupado (ADR 0025).
- Hoy la falta del modelo se avisa en rojo en la píldora. Como primera impresión de la app no sirve (ADR 0025).

## 2. Alcance

**Entra:**

- Descarga del modelo elegido y del VAD desde Hugging Face, con barra de progreso, verificación SHA-256 y botón Cancelar.
- Una descarga cortada o cancelada se retoma desde donde quedó.
- La descarga sigue en segundo plano al cerrar la ventana. La bandeja muestra el avance y la píldora avisa al terminar.
- Pestaña Modelo en los ajustes: ver los dos modelos, descargar el que falta y cambiar entre ellos.
- Ventana de primer arranque con tres pasos: modelo, prueba de micrófono y dictado de prueba. Se abre cuando falta el modelo.
- Prueba de micrófono con medidor de volumen y selector de micrófono, mientras el modelo se descarga.
- Dictado de prueba con el atajo real en un cuadro de texto. El atajo se puede cambiar ahí mismo.
- Un modelo dañado o incompleto cuenta como faltante.
- Documentación: secciones 5, 6.1, 7 y 9 de la especificación, `CLAUDE.md` y `README.md`.
- Dos ADR en `docs/adr/`, el `0024` y el `0025`.

**Fuera de alcance (para specs futuros):**

- Borrar desde la app el modelo que no está en uso.
- Reintentar la descarga sin que la persona lo pida.
- Descargar los dos modelos a la vez.
- Usar el proxy configurado en Windows.
- Volver a abrir el primer arranque desde los ajustes.
- Medidor de volumen en la pestaña Audio. La persona lo dejó fuera de M4 en SPEC 04.
- Buscar versiones nuevas de los modelos.
- Descarga de modelos desde `dicta-cli`.
- Instalador, icono propio y firma: M6.
- Pruebas con WebdriverIO: M5.
- Permisos de micrófono y Accesibilidad en macOS. En M4, macOS solo compila y pasa las pruebas en la CI.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. `dicta-core` no cambia. El formato de `settings.json` y `history.json` tampoco cambia: `model` ya existe (ADR 0015).

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `crates/dicta-adapters/src/models.rs` | `ModelFile` con URL, tamaño y SHA-256 de cada archivo |
| `crates/dicta-adapters/src/download.rs` | Descarga, reanudación y verificación |
| `crates/dicta-adapters/src/audio.rs` | `LevelMonitor`, para la prueba de micrófono |
| `crates/dicta-adapters/tests/download.rs`, `models.rs` y `audio.rs` | Pruebas nuevas |
| `crates/dicta-adapters/Cargo.toml` | `ureq` y `sha2` |
| `deny.toml` | `ureq` solo puede entrar por `dicta-adapters` |
| `apps/desktop/src-tauri/src/downloads.rs` | Estado de la descarga, su hilo y sus comandos |
| `apps/desktop/src-tauri/src/welcome_window.rs` | Crear, enfocar y cerrar la ventana `welcome` |
| `apps/desktop/src-tauri/src/mic_test.rs` | Comandos de la prueba de micrófono |
| `apps/desktop/src-tauri/src/settings.rs` | `set_model`, el modelo en `SettingsPayload` y `settings:changed` |
| `apps/desktop/src-tauri/src/notices.rs` | `modelReady` y `downloadFailed`. Desaparece `modelMissing` |
| `apps/desktop/src-tauri/src/tray.rs` | Avance de la descarga en el texto |
| `apps/desktop/src-tauri/src/main.rs` | Modelo dañado, primer arranque y comandos nuevos |
| `apps/desktop/src-tauri/capabilities/default.json` | Suma la ventana `welcome` |
| `apps/desktop/src/App.tsx` | Elige también el primer arranque |
| `apps/desktop/src/ipc/commands.ts` y `events.ts` | Comandos, eventos y tipos nuevos |
| `apps/desktop/src/viewmodels/useModels.ts` | ViewModel de los modelos y la descarga |
| `apps/desktop/src/viewmodels/useMicTest.ts` y `micTest.ts` | ViewModel de la prueba de micrófono y su lógica como funciones puras |
| `apps/desktop/src/viewmodels/useStartupNotice.ts` | Sustituye a `useBusyHotkey.ts`: devuelve el motivo, no solo si el atajo está ocupado |
| `apps/desktop/src/viewmodels/useSettings.ts` | `changeModel`, y volver a leer con `settings:changed` |
| `apps/desktop/src/components/DownloadBar.tsx` | Barra de progreso, Cancelar y Reintentar |
| `apps/desktop/src/components/settings/ModelTab.tsx` | Pestaña Modelo |
| `apps/desktop/src/components/settings/HotkeyField.tsx` y `MicrophoneSelect.tsx` | Salen de `GeneralTab.tsx` y `AudioTab.tsx`, para usarlos también en el primer arranque |
| `apps/desktop/src/components/welcome/` | `WelcomeWindow.tsx`, `ModelStep.tsx`, `MicrophoneStep.tsx`, `DictationStep.tsx` y `Welcome.css` |

**Dependencias nuevas en `dicta-adapters`.** No hay dependencias nuevas en la interfaz.

| Crate | Uso | Features |
| --- | --- | --- |
| `ureq` 3 | Cliente HTTP bloqueante | `native-tls-no-default`, sin las de por defecto |
| `sha2` 0.11 | SHA-256 | Las de por defecto |

**Archivos de modelo** (`models.rs`):

```rust
pub struct ModelFile {
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64, // bytes
    pub sha256: &'static str,
}
pub const VAD_MODEL: ModelFile;
pub fn voice_model(choice: ModelChoice) -> &'static ModelFile;
pub fn is_installed(models: &Path, file: &ModelFile) -> bool; // existe y mide `size`
pub fn missing_files(models: &Path, choice: ModelChoice) -> Vec<&'static ModelFile>; // primero el VAD
```

- `voice_model` y `VAD_MODEL` sustituyen a `model_file` y `VAD_MODEL_FILE`. La CLI y las pruebas usan los nombres nuevos.
- Las URL, los tamaños y los hashes son los de la tabla «Modelos» del README.

**Descarga** (`download.rs`):

```rust
pub enum DownloadError { Network(String), Storage(String), Checksum, Cancelled }

pub fn download(
    file: &ModelFile,
    models: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64), // bytes del archivo que ya están en disco
) -> Result<(), DownloadError>;
pub fn partial_size(models: &Path, file: &ModelFile) -> u64; // 0 si no hay descarga a medias
pub fn verify(models: &Path, file: &ModelFile) -> io::Result<bool>; // compara el SHA-256
```

- Escribe en `{name}.part`, dentro de `models/`. Al terminar compara el SHA-256 del archivo completo y lo renombra a `{name}`. Un archivo con el nombre final siempre está verificado.
- Si ya hay un `.part`, pide el resto con `Range: bytes={tamaño}-`:

| Situación | Qué hace |
| --- | --- |
| Responde `206` | Sigue escribiendo al final |
| Responde `200` | Empieza de cero |
| El `.part` ya mide `size` | No usa la red: solo verifica |
| El `.part` mide más que `size` | Lo borra y empieza de cero |
| El SHA-256 no coincide | Borra el `.part` y devuelve `Checksum` |
| Red caída o cancelación | Conserva el `.part` |

- Nunca escribe más de `size` bytes, aunque el servidor mande más.
- Límites de tiempo: 15 s para conectar y 20 s sin recibir datos. No hay límite para la descarga completa.
- Revisa `cancel` después de cada lectura. Con la red colgada, cancelar tarda como máximo 20 s.
- La petición no lleva datos de la persona ni del equipo.

**Medidor de la prueba** (`audio.rs`):

```rust
pub struct LevelMonitor { /* hilo dueño del stream */ }
impl LevelMonitor {
    pub fn start(microphone: Option<String>, on_level: LevelCallback) -> Result<Self, CoreError>;
}
// Soltarlo cierra el micrófono.
```

- Mide el nivel igual que `CpalAudioSource`, pero descarta las muestras. No guarda audio ni en memoria (RNF-03).

**Estado de la descarga** (`downloads.rs`):

```rust
pub enum DownloadState {
    Idle,
    Downloading { model: ModelChoice, downloaded: u64, total: u64 },
    Applying { model: ModelChoice }, // los archivos ya están; la sesión se reinicia
    Failed { model: ModelChoice, error: DownloadFailure },
}
pub enum DownloadFailure { Network, Storage, Checksum }
```

Orden de una descarga, en el hilo `dicta-descarga`:

1. `start_download` solo empieza desde `Idle` o `Failed`. En otro estado no hace nada.
2. Baja los archivos de `missing_files`. `total` suma sus tamaños, y `downloaded` incluye lo que ya había en los `.part`.
3. Al terminar pasa a `Applying`, guarda el modelo en los ajustes y reinicia la sesión con el mismo camino que `set_model` (ADR 0022). Si hay un dictado en curso, espera.
4. Reinicia aunque el modelo de los ajustes no cambie, si la app estaba sin modelo.
5. Pasa a `Idle`.

- Si se cancela, pasa a `Idle`. Si falla, pasa a `Failed` con el motivo, y el detalle sale en stderr.
- Hasta el paso 3, los ajustes y la sesión no cambian: se sigue dictando con el modelo actual.
- «Salir» no espera la descarga. El `.part` queda en disco.

**Comandos de Tauri:**

| Comando | Devuelve |
| --- | --- |
| `get_models()` | `ModelsPayload` |
| `start_download(model)` y `cancel_download()` | Nada. El avance llega por evento. |
| `set_model(model)` | `SettingsPayload` ya aplicado |
| `start_mic_test(microphone)` | Nada, o un error si el micrófono no abre. Sustituye a la prueba anterior. |
| `stop_mic_test()` | Nada |
| `close_welcome()` | Nada. Cierra la ventana `welcome`. |

**Eventos nuevos:**

| Evento | Payload | Cuándo |
| --- | --- | --- |
| `model:download` | `DownloadPayload` | En cada cambio de estado, y hasta 10 veces por segundo mientras descarga |
| `settings:changed` | Nada | Después de guardar y aplicar un ajuste |
| `microphone:level` | `{ "level": 0.42 }` | 20 veces por segundo durante la prueba de micrófono |

```ts
export type ModelName = "fast" | "accurate";

export interface ModelInfo {
  name: ModelName;
  size: number; // bytes del modelo de voz
  installed: boolean; // el modelo y el VAD están completos
  partial: number; // bytes de una descarga a medias del modelo de voz
}

export type DownloadPayload =
  | { state: "idle" }
  | { state: "downloading"; model: ModelName; downloaded: number; total: number }
  | { state: "applying"; model: ModelName }
  | { state: "failed"; model: ModelName; error: "network" | "storage" | "checksum" };

export interface ModelsPayload {
  models: ModelInfo[];
  download: DownloadPayload;
}
```

- `SettingsPayload` suma `model: ModelName`, y `SettingsError` suma `"modelMissing"`.
- `set_model` comprueba el SHA-256 del modelo antes de guardar. Si falta, devuelve `modelMissing`. Si está dañado, además lo borra. En los dos casos el modelo actual sigue funcionando.
- `useSettings` vuelve a leer los ajustes con `settings:changed`. Así la ventana ve el modelo que aplicó la descarga, y dos ventanas abiertas muestran lo mismo.
- `microphone:level` es distinto de `audio:level`, para que la prueba no mueva la onda de la píldora.

**Modelo dañado al arrancar** (`main.rs`):

| Comprobación | Cuándo | Si falla |
| --- | --- | --- |
| Tamaño del modelo de voz y del VAD | En cada arranque | Cuenta como faltante |
| SHA-256 del VAD (menos de 1 MB) | En cada arranque | Se borra y cuenta como faltante |
| SHA-256 del modelo de voz | Solo si whisper.cpp no lo pudo cargar | Se borra y cuenta como faltante |

- El VAD se comprueba siempre porque whisper.cpp no lo abre hasta el primer dictado. Un VAD dañado no se notaría al arrancar.
- Si el modelo de voz no carga pero su SHA-256 coincide, el motivo sigue siendo `Other`.

**Ventana de primer arranque** (`welcome_window.rs`):

| Propiedad | Valor |
| --- | --- |
| Etiqueta y título | `welcome`, `dicta-me` |
| Tamaño inicial y mínimo | 600 × 540 px lógicos, centrada |
| Página | `index.html` |

- Se crea, se muestra y se destruye igual que la ventana `settings` (ADR 0023). En `Quitting` no se abre.
- Al destruirse, suelta la prueba de micrófono.

| Origen | Qué se abre |
| --- | --- |
| La app se queda sin dictado porque falta el modelo | `welcome`, en lugar del aviso rojo de la píldora |
| Segunda copia de dicta-me, si falta el modelo | `welcome` |
| Segunda copia de dicta-me, en otro caso | `settings`, como en SPEC 05 |
| Ajustes e Historial, en la bandeja | `settings`, siempre |
| Termina la descarga, el atajo está ocupado y `welcome` está cerrada | `settings` en General, como al arrancar |

**Pasos del primer arranque:**

| Paso | Contenido | Para avanzar |
| --- | --- | --- |
| 1. Modelo | Los dos modelos con su tamaño. Viene marcado el que tiene una descarga a medias o, si no hay, el de los ajustes. | Descargar, o usar uno ya descargado |
| 2. Micrófono | Selector y medidor de volumen | Continuar, siempre activo |
| 3. Dictado de prueba | Atajo con «Cambiar», y un cuadro de texto con el foco | Terminar, siempre activo |

- La barra de la descarga se ve abajo en los tres pasos. Cancelar regresa al paso 1.
- La ventana empieza en el paso 2 si ya hay una descarga en curso.
- El micrófono solo está abierto en el paso 2.
- El paso 3 espera a que la descarga llegue a `idle` y no haya motivo en `startup_notice`. El texto llega al cuadro por el camino real: atajo, transcripción y Ctrl+V.
- Terminar cierra la ventana. Si la descarga sigue, continúa en segundo plano.

**Prueba de micrófono** (`micTest.ts`):

```ts
export const VOICE_LEVEL = 0.35; // nivel que cuenta como voz
export const VOICE_COUNT = 5; // niveles seguidos, unos 250 ms
export const SILENCE_MS = 5000; // sin voz durante este tiempo, muestra la sugerencia
```

**Bandeja** (`tray.rs`): `tray_view(status, download: Option<u8>)` recibe el porcentaje de la descarga en curso. `tooltip` pasa a ser `String`. La bandeja solo se actualiza cuando cambia el porcentaje entero.

| `AppStatus` | Texto con una descarga al 42 % |
| --- | --- |
| `Unavailable(ModelMissing)` | `dicta-me: descargando el modelo (42 %)` |
| `Ready` | `dicta-me: listo para dictar. Descargando un modelo (42 %)` |
| Los demás | Sin cambios |

**Avisos de la píldora** (`notices.rs`). Los dos salen solo si no hay ninguna ventana `welcome` ni `settings` abierta:

| Aviso | Tipo | Texto |
| --- | --- | --- |
| `modelReady` | info | `El modelo está listo. Ya puedes dictar` |
| `downloadFailed` | error | `No se pudo descargar el modelo. Reintenta en Ajustes` |

- `modelReady` no sale si la app se quedó sin dictado por otro motivo. En ese caso sale el aviso de ese motivo.
- `startup_notice` devuelve `null` cuando falta el modelo.

**Textos:**

| Lugar | Texto |
| --- | --- |
| Modelo rápido | `Rápido` · `Responde antes. Recomendado para la mayoría de las computadoras` |
| Modelo preciso | `Preciso` · `Se equivoca menos, pero tarda más en escribir` |
| Estado de un modelo | `60 MB`, `Descargado` o `En uso` |
| Pestaña Modelo, botones | `Descargar y usar`, `Continuar descarga` o `Usar` |
| Paso 1, título | `Te damos la bienvenida a dicta-me` |
| Paso 1, explicación | `Elige el modelo que convierte tu voz en texto. Se descarga una sola vez y después todo funciona sin internet` |
| Paso 1, botones | `Descargar`, `Continuar descarga` o `Usar este modelo` |
| Barra, descargando | `Descargando el modelo: 25 de 61 MB` y el botón `Cancelar` |
| Barra, cancelando | `Cancelando…` |
| Barra, aplicando | `Preparando el modelo…` |
| Pestaña Modelo, aplicando más de 500 ms | `Se aplicará al terminar el dictado en curso` |
| Error `network` | `Se cortó la descarga. Revisa tu conexión a internet` y el botón `Reintentar` |
| Error `storage` | `No se pudo guardar el modelo. Revisa que haya espacio en el disco` y el botón `Reintentar` |
| Error `checksum` | `El archivo llegó dañado. Hay que descargarlo otra vez` y el botón `Reintentar` |
| `modelMissing` en `set_model` | `Ese modelo falta o está dañado. Descárgalo otra vez` |
| Paso 2, título | `Prueba tu micrófono` |
| Paso 2, esperando voz | `Di algo en voz alta` |
| Paso 2, voz detectada | `Te escuchamos bien` |
| Paso 2, sin voz tras 5 s | `No se oye nada. Elige otro micrófono o revisa que no esté silenciado` |
| Paso 2, el micrófono no abre | `No se pudo usar el micrófono. Revisa que Windows permita usarlo a las apps de escritorio` |
| Paso 2, nota | `El audio nunca se guarda ni sale de tu equipo` |
| Paso 3, título | `Haz tu primer dictado` |
| Paso 3, modo mantener | `Mantén {atajo}, di «Hola, este es mi primer dictado» y suelta` |
| Paso 3, modo alternar | `Pulsa {atajo}, di «Hola, este es mi primer dictado» y pulsa otra vez` |
| Paso 3, sin modelo | `Podrás dictar en cuanto termine la descarga` |
| Paso 3, dictado hecho | `¡Listo! Funciona igual en cualquier app: pon el cursor donde quieras escribir y usa el atajo` |
| Paso 3, nota | `dicta-me sigue abierto en los iconos junto al reloj. Ahí están los ajustes y el historial` |

- Las pestañas quedan en este orden: General, Audio, Modelo, Diccionario e Historial.
- Mientras hay una descarga en curso, los botones de los dos modelos quedan desactivados.
- La barra usa `<progress>` y el medidor `role="meter"`. Los dos llevan etiqueta visible.
- El primer arranque usa los controles, los colores y el tema de la ventana de ajustes, y se puede completar solo con el teclado.

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-06-modelos-y-primer-arranque` y un solo PR hacia `master`. Cada paso es un commit con el patrón que usa la persona en las ramas de spec, por ejemplo `Modulo 4 | Step 1 implemented`. El título del PR sigue Conventional Commits y lleva los IDs.

Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan estos comandos:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo deny check`
- `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test`

Las pruebas de `src-tauri` van dentro de sus módulos, como en SPEC 04 y SPEC 05.

**Pasos:**

1. **Catálogo y descarga.**
   - Agregar `ModelFile` a `models.rs` y crear `download.rs`, con `ureq` y `sha2`.
   - Sumar `ureq` a `deny.toml`, con `dicta-adapters` como único wrapper.
   - Crear `docs/adr/0024-descarga-de-modelos.md`.

   Pruebas en `crates/dicta-adapters/tests/models.rs`:
   - `rf07_model_files_match_model_choice`, con las funciones nuevas.
   - `rf08_readme_lists_every_model_file`: el README contiene la URL y el SHA-256 de cada archivo.
   - `rf08_wrong_size_counts_as_missing`

   Pruebas en `crates/dicta-adapters/tests/download.rs`, con un servidor HTTP local hecho con `TcpListener`:
   - `rf08_downloads_verifies_and_renames`
   - `rf08_resumes_a_partial_download`
   - `rf08_starts_over_when_the_server_ignores_range`
   - `rf08_wrong_hash_deletes_the_partial_file`
   - `rf08_dropped_connection_keeps_the_partial_file`
   - `rf08_cancel_keeps_the_partial_file`
   - `rf08_never_writes_more_than_the_expected_size`
   - `rf08_downloads_the_vad_from_hugging_face`, con `#[ignore]` porque necesita internet.

   Verificación: `cargo test -p dicta-adapters` pasa, y la prueba con internet pasa con `--ignored` en esta PC.
2. **Cambiar de modelo y modelo dañado.**
   - Agregar `set_model`, `settings:changed` y el modelo de `SettingsPayload`.
   - `load_model` aplica la tabla de modelo dañado.
   - `useSettings` suma `changeModel` y vuelve a leer con `settings:changed`.

   Pruebas en `main.rs` y `settings.rs`:
   - `rf08_damaged_vad_is_deleted_and_counts_as_missing`
   - `rf08_damaged_voice_model_is_deleted_only_after_a_failed_load`
   - `rf07_maps_settings_to_payload` y `rf07_maps_settings_errors_to_names`, con los valores nuevos.

   Prueba con Vitest: `rf07_reloads_settings_when_they_change_elsewhere`.

   Verificación: con `tauri dev` y el VAD cambiado por otro archivo del mismo tamaño, al arrancar el archivo se borra y la bandeja dice que falta el modelo.
3. **Descarga en la app.**
   - Crear `downloads.rs` con su hilo, sus comandos y el evento `model:download`.
   - Mostrar el avance en la bandeja, y agregar los avisos `modelReady` y `downloadFailed`.

   Pruebas en `downloads.rs`, `tray.rs` y `notices.rs`:
   - `rf08_maps_download_states_to_payload`
   - `rf08_only_one_download_at_a_time`
   - `rf08_progress_adds_partial_and_finished_files`
   - `rf08_notifies_only_without_open_windows`
   - `rf06_tray_view_for_every_status`, con la descarga en curso.
   - `rf05_maps_notices_to_payload`, con los avisos nuevos.

   Prueba con Vitest: `rf08_model_ready_notice_is_not_an_error`.

   Verificación: las pruebas pasan. La descarga se prueba a mano en el paso 4, que trae los botones.
4. **Pestaña Modelo.**
   - Crear `ModelTab.tsx`, `DownloadBar.tsx` y `useModels.ts`.

   Pruebas con Vitest:
   - `rf07_shows_both_models_with_size_and_state`
   - `rf07_changes_to_an_installed_model`
   - `rf08_downloads_and_uses_a_missing_model`
   - `rf08_shows_progress_and_cancels`
   - `rf08_shows_every_download_error_with_retry`
   - `rf08_offers_to_continue_a_partial_download`
   - `rf08_disables_model_buttons_while_downloading`

   Verificación: con `tauri dev`, pasar de Rápido a Preciso descarga el modelo, y mientras tanto se puede dictar. Al terminar, el siguiente dictado usa el preciso.
5. **Ventana de primer arranque y paso Modelo.**
   - Crear `welcome_window.rs`, `WelcomeWindow.tsx`, `ModelStep.tsx` y `Welcome.css`. Por ahora, después del paso 1 la ventana muestra la barra y el botón Terminar.
   - Abrir la ventana cuando falta el modelo. Quitar el aviso `modelMissing` de Rust y de la píldora.
   - La segunda copia abre la ventana que corresponda.
   - Crear `docs/adr/0025-primer-arranque.md`, que completa los ADR 0019, 0020 y 0023.

   Prueba en `main.rs`: `rf08_second_copy_opens_welcome_only_without_model`.

   Pruebas con Vitest:
   - `rf08_welcome_window_renders_the_first_step`
   - `rf08_preselects_the_partial_model_or_the_saved_one`
   - `rf08_uses_an_already_installed_model`
   - `rf08_cancel_returns_to_the_model_step`

   Verificación: con `models/` renombrada, `tauri dev` abre el primer arranque y la píldora no muestra ningún error. Al terminar la descarga, el atajo dicta sin reiniciar la app.
6. **Prueba de micrófono.**
   - Agregar `LevelMonitor` a `audio.rs` y crear `mic_test.rs`.
   - Mover el selector a `MicrophoneSelect.tsx`. Crear `MicrophoneStep.tsx`, `useMicTest.ts` y `micTest.ts`.

   Prueba en `crates/dicta-adapters/tests/audio.rs`: `rf02_level_monitor_reports_levels`, con `#[ignore]` porque necesita micrófono.

   Pruebas con Vitest:
   - `rf08_mic_test_confirms_voice_after_enough_levels`
   - `rf08_mic_test_ignores_a_short_noise`
   - `rf08_mic_test_suggests_another_microphone_after_five_seconds`
   - `rf08_mic_test_restarts_with_the_chosen_microphone`
   - `rf08_mic_test_stops_when_leaving_the_step`
   - `rf08_mic_test_explains_a_microphone_that_does_not_open`
   - `rf08_continue_is_always_enabled`

   Verificación: con `tauri dev`, el medidor sube al hablar mientras avanza la descarga. Al salir del paso o cerrar la ventana, el icono de micrófono de Windows desaparece.
7. **Dictado de prueba.**
   - Mover el control del atajo a `HotkeyField.tsx`. Crear `DictationStep.tsx` y `useStartupNotice.ts`.
   - Abrir General si el atajo queda ocupado al terminar la descarga con `welcome` cerrada.

   Pruebas con Vitest:
   - `rf08_dictation_step_waits_for_the_model`
   - `rf08_dictation_step_shows_the_hotkey_for_each_mode`
   - `rf08_dictation_step_confirms_the_first_text`
   - `rf08_dictation_step_offers_another_hotkey_when_taken`
   - `rf08_finish_closes_the_window`

   Verificación: con `tauri dev` y un atajo ocupado, el paso 3 explica el motivo. Al elegir otro atajo, el dictado de prueba escribe en el cuadro.
8. **Documentación.**
   - En la especificación:
     - Sección 5: cuándo aparece el primer arranque, qué pasa al cerrarlo, la ventana nueva en la tabla de superficies y la pestaña Modelo sin «desde SPEC 06».
     - Diagrama 6.1: la descarga de modelos en `dicta-adapters` y sus comandos en `src-tauri`.
     - Sección 7: `ureq` y `sha2` en la tabla del stack.
     - Sección 9: SPEC 06 cubre también la prueba de micrófono y el dictado de prueba.
   - En el README, «Modelos» explica la descarga desde la app y deja los comandos manuales para la CLI y los equipos sin internet. «Ajustes» suma la pestaña Modelo.
   - En `CLAUDE.md`, la descarga de modelos en la línea de `crates/dicta-adapters`.
   - Completar los ADR 0024 y 0025.

   Verificación: `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

Las pruebas a mano usan `pnpm --dir apps/desktop tauri dev`. Para probar el primer arranque se cierra la app y se renombra la carpeta `models/` de `%APPDATA%\io.github.jalector.dictame`.

**Primer arranque (RF-08):**

- [x] Sin modelos, al arrancar se abre la ventana de bienvenida y la píldora no muestra ningún error.
- [x] Descargar el modelo rápido muestra una barra que avanza, y se puede probar el micrófono mientras tanto.
- [x] El medidor sube al hablar y baja al callar. Al elegir otro micrófono, mide el nuevo.
- [x] Con el micrófono silenciado, a los 5 segundos aparece la sugerencia y Continuar sigue activo.
- [x] El dictado de prueba escribe en el cuadro de texto lo que se dictó con el atajo.
- [x] Con el atajo ocupado por otra app, el paso 3 permite elegir otro y dictar sin salir de la ventana.
- [x] Los tres pasos se pueden completar solo con el teclado.
- [x] Del arranque sin modelos al primer dictado pasan menos de 3 minutos con el modelo rápido.
- [x] En el siguiente arranque, con el modelo ya descargado, la ventana no aparece.

**Descarga (RF-08, RNF-04):**

- [x] Los archivos descargados tienen el tamaño y el SHA-256 de la tabla del README.
- [x] Al apagar el Wi-Fi durante la descarga aparece «Se cortó la descarga. Revisa tu conexión a internet» en 20 segundos o menos.
- [x] Al volver el Wi-Fi, Reintentar sigue desde donde quedó.
- [x] Al salir de la app a media descarga y volver a abrirla, el botón dice «Continuar descarga» y la barra no empieza en cero.
- [x] Cancelar regresa a la elección de modelo, y permite descargar el otro.
- [x] Al cerrar la ventana la descarga sigue, y la bandeja muestra el porcentaje.
- [x] Con las ventanas cerradas, la píldora avisa «El modelo está listo. Ya puedes dictar» y el atajo dicta sin reiniciar la app.
- [x] Con los modelos descargados y el Wi-Fi apagado, la app arranca y dicta.

**Pestaña Modelo (RF-07):**

- [x] Muestra los dos modelos con su tamaño y cuál está en uso.
- [x] «Descargar y usar» en el modelo que falta permite seguir dictando con el actual y cambia solo al terminar.
- [x] Volver a un modelo ya descargado no usa la red.
- [x] Un cambio de modelo durante un dictado espera a que termine: el texto se pega y se guarda en el historial.
- [x] El modelo elegido sigue ahí después de cerrar y abrir la app.
- [x] Con el primer arranque y los ajustes abiertos a la vez, las dos ventanas muestran el mismo avance.

**Archivos dañados:**

- [x] Con un modelo de voz recortado a la mitad, al arrancar se abre la ventana de bienvenida.
- [x] Con un VAD del mismo tamaño y otro contenido, al arrancar se abre la ventana de bienvenida.

**Código, pruebas y documentación:**

- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] `crates/dicta-core/` no cambia.
- [x] `ureq` solo aparece en `dicta-adapters`, y `cargo deny check` lo comprueba.
- [x] `package.json` no suma dependencias.
- [x] El formato de `settings.json` y `history.json` no cambia.
- [x] El aviso `modelMissing` ya no existe en `apps/desktop/src/` como aviso de la píldora.
- [x] Las secciones 5, 6.1, 7 y 9 de `docs/especificacion.md`, `CLAUDE.md` y `README.md` reflejan este spec.
- [x] `docs/adr/` contiene los ADR `0024` y `0025`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] RF-05 a RF-11 se pueden probar a mano en Windows, con lo que M4 queda terminado.
- [x] `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR, que cita RF-07, RF-08, RNF-03 y RNF-04.

## 6. Decisiones

**Elegidas por la persona:**

- **Sí:** el primer arranque aparece siempre que falta el modelo. Se sabe mirando el disco y no se guarda nada nuevo.
- **No:** repetirlo hasta completar los pasos. Cambiaría el formato de `settings.json`.
- **Sí:** probar el micrófono mientras se descarga el modelo. Aprovecha la espera y ayuda a la meta de 3 minutos.
- **No:** un paso tras otro.
- **Sí:** la descarga sigue en segundo plano al cerrar la ventana.
- **No:** cancelarla al cerrar, ni preguntar antes de cerrar.
- **Sí:** una descarga cortada se retoma con Reintentar.
- **No:** empezar de cero, que con el modelo preciso cuesta otros 190 MB, ni reintentos automáticos.
- **Sí:** «Descargar y usar» en la pestaña Modelo. Un clic accidental no baja 190 MB.
- **No:** descargar al elegir el modelo, ni descargar y elegir en dos acciones.
- **Sí:** el modelo anterior se conserva en disco. Volver a él es inmediato y no necesita internet.
- **No:** un botón Borrar, ni borrarlo solo.
- **Sí:** la prueba de micrófono y el dictado de prueba se pueden saltar. Nadie se queda atascado por un micrófono que falla.
- **Sí:** el atajo ocupado se cambia dentro del primer arranque.
- **No:** mandar a la persona a la pestaña General a la mitad del proceso.
- **Sí:** un modelo dañado cuenta como faltante. Al arrancar se compara solo el tamaño del modelo de voz, y su SHA-256 se calcula si no carga.
- **No:** calcular el SHA-256 del modelo de voz en cada arranque, ni avisar sin arreglarlo.
- **Sí:** selector de micrófono junto al medidor.
- **Sí:** el primer arranque es una ventana aparte. Ajustes e Historial abren siempre la suya.
- **Sí:** botón Cancelar, que conserva lo descargado.

**Técnicas, con la opción más simple que respeta la especificación:**

- **Sí:** `ureq` con el TLS del sistema. Es bloqueante, como los demás hilos de la app, y suma 28 crates. Se comprobó que descarga de Hugging Face, retoma con `Range` y pasa `cargo deny`.
- **No:** `reqwest`, que suma 117 crates, ni `tauri-plugin-http`, que pondría la red en la interfaz.
- **Sí:** la descarga vive en `dicta-adapters`, sin un puerto nuevo en el núcleo. La sesión no descarga nada, igual que no lista micrófonos (ADR 0023).
- **Sí:** `deny.toml` limita `ureq` a `dicta-adapters`. RNF-04 pide una sola llamada de red, y así queda en un solo lugar.
- **Sí:** el modelo elegido se guarda al terminar la descarga, no al empezar. Si se corta, el dictado sigue con el modelo que funciona.
- **Sí:** saber qué descarga quedó a medias mirando los archivos `.part`. No hay un estado aparte que se pueda contradecir.
- **Sí:** el SHA-256 del VAD se comprueba en cada arranque. Mide menos de 1 MB, y whisper.cpp no lo abre hasta el primer dictado.
- **Sí:** `set_model` verifica el SHA-256 antes de guardar. Si el archivo está dañado, no hay nada que deshacer, como con el atajo.
- **Sí:** aplicar el modelo descargado desde Rust. La ventana puede estar cerrada.
- **Sí:** `settings:changed` sin datos. Las ventanas vuelven a leer los ajustes, y el disco decide.
- **Sí:** quitar el aviso `modelMissing`. La ventana de primer arranque lo sustituye, como anticipó SPEC 04.
- **Sí:** los avisos de la descarga solo salen sin ventanas abiertas. Con una abierta, la barra ya lo dice.
- **Sí:** la pestaña Modelo va después de Audio. Diccionario e Historial son contenido, no configuración.
- **Sí:** `LevelMonitor` aparte de `CpalAudioSource`. Reutilizar la grabación acumularía en memoria el audio de toda la prueba.
- **No:** descargar los modelos desde una revisión fija del repositorio de Hugging Face. El SHA-256 ya detecta cualquier cambio, y el README y la CI usan las mismas URL.
- **Sí:** commits con el patrón `Modulo 4 | Step N implemented`, como en SPEC 04 y SPEC 05.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Hugging Face cambia o quita un archivo, y nadie puede descargar. | El SHA-256 evita usar un archivo distinto. La solución es una versión nueva con otra URL. El README conserva los pasos manuales. |
| Una red de empresa bloquea Hugging Face o exige el proxy de Windows. | El error lo explica y los modelos se pueden copiar a mano. El TLS del sistema acepta los certificados de la empresa. |
| El Wi-Fi se queda colgado sin cerrar la conexión. | 20 segundos sin datos cuentan como un corte. |
| La descarga termina durante un dictado. | El cambio usa el mismo reinicio de SPEC 05, que espera a que termine (ADR 0022). |
| Dos hilos escriben el mismo `.part` después de cancelar y volver a empezar. | La descarga solo pasa a `Idle` cuando su hilo termina. Hasta entonces, no empieza otra. |
| El disco se llena a media descarga. | El error `storage` lo explica. El `.part` queda y se retoma al liberar espacio. |
| Una descarga cancelada deja hasta 190 MB en un `.part`. | Se acepta. Se retoma si la persona vuelve a elegir ese modelo. |
| La prueba deja el micrófono abierto al cerrar la ventana, porque React no alcanza a avisar. | Rust suelta el `LevelMonitor` cuando la ventana se destruye. |
| El límite de voz de 0.35 no sirve para todos los micrófonos. | Es una constante, y Continuar nunca depende de ella. Se ajusta a mano en el paso 6. |
| El dictado de prueba se pega fuera del cuadro porque perdió el foco. | El cuadro recibe el foco al entrar al paso y al cambiar el atajo. El texto queda en el historial (RNF-08). |
| Con el modelo preciso, una laptop modesta tarda más de 3 s en escribir. | RNF-01 aplica al rápido, que viene marcado. El texto del preciso avisa que tarda más. |
| Windows esconde el icono de la bandeja y la persona cree que la app se cerró al terminar. | El último paso dice dónde queda dicta-me. Abrirla otra vez muestra la ventana. |
| `Cargo.lock` cambia y la puerta de latencia tiene poco margen. | La transcripción no cambia. El workflow `latency` corre en el PR. |

## Lo que **no** está en este spec

- Borrar modelos desde la app.
- Reintentos automáticos y descargas simultáneas.
- Proxy de Windows.
- Volver a abrir el primer arranque desde los ajustes.
- Medidor de volumen en la pestaña Audio.
- Buscar versiones nuevas de los modelos.
- Descargar modelos con `dicta-cli`.
- Pruebas de extremo a extremo (M5), e instalador, icono y firma (M6).
- Permisos y primer arranque en macOS.

Cada uno de estos temas, si llega, va en su propio spec.
