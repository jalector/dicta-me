# SPEC 05 — M4 · Ajustes e historial

> **Estado:** Implementado
> **Depende de:** SPEC 02, SPEC 03, SPEC 04
> **Fecha:** 2026-12-23
> **Requerimientos:** RF-07, RF-09, RF-10, RF-11, RNF-08
> **Objetivo:** Agregar una ventana con las pestañas General, Audio, Diccionario e Historial, que aplica cada cambio al instante sin reiniciar la app.

## 1. Por qué existe este spec

SPEC 04 entregó la píldora y la bandeja. El atajo, el modo, el micrófono y el diccionario todavía se cambian a mano en `settings.json`, y hay que reiniciar la app. El historial se guarda, pero no se puede ver.

SPEC 04 dividió M4 en tres specs. Este es el segundo. El último, SPEC 06, trae la descarga de modelos, la pestaña Modelo y el primer arranque.

Hay varios puntos abiertos que este spec cierra:

- La sesión lee los ajustes una sola vez, al arrancar (ADR 0010). SPEC 04 decidió aplicarlos reiniciando la sesión y reutilizando el modelo cargado, pero hoy la sesión es la dueña del modelo y lo suelta al terminar (ADR 0022).
- Soltar la sesión mientras graba descarta el audio sin avisar. La píldora se quedaría en «Escuchando» (ADR 0022).
- Un reemplazo por un salto de línea deja puntuación suelta, como `"Hola. \n. Adiós"`. El ADR 0009 lo dejó para M4 (ADR 0021).
- La especificación no dice cómo se elige un atajo ni qué pasa si otra app ya lo usa (ADR 0023).
- SPEC 04 dejó abierto si la ventana necesita una librería de componentes (ADR 0023).

## 2. Alcance

**Entra:**

- Ventana `settings`, que se crea al abrirla y se destruye al cerrarla, con cuatro pestañas: General, Audio, Diccionario e Historial.
- Historial y Ajustes activos en el menú de la bandeja. Cada uno abre la ventana en su pestaña.
- Pestaña General: cambiar el atajo pulsando la combinación y elegir el modo mantener o alternar.
- Pestaña Audio: elegir el micrófono. Si el elegido no está, aparece como «(no conectado)».
- Pestaña Diccionario: agregar, editar y borrar reemplazos, con un botón «Salto de línea».
- Pestaña Historial: los últimos 20 textos completos, con fecha, hora y botón Copiar. Se actualiza al dictar.
- Cada cambio se guarda y se aplica al instante. Si hay un dictado en curso, se aplica al terminar.
- Reinicio de la sesión que reutiliza el modelo cargado y conserva la pausa.
- Limpieza de la puntuación pegada a un reemplazo que solo es un salto de línea, en `dicta-core`.
- Si el atajo está ocupado al arrancar, se abre la pestaña General con el motivo. Al elegir otro atajo, el dictado arranca sin reiniciar la app.
- Abrir dicta-me por segunda vez también abre la ventana.
- Documentación: secciones 5, 6.1 y 9 de la especificación, y `README.md`.
- Tres ADR en `docs/adr/`, del `0021` al `0023`.

**Fuera de alcance (para specs futuros):**

- Pestaña Modelo y cambiar entre rápido y preciso: SPEC 06. Con eso se cierra RF-07.
- Descarga de modelos, prueba de micrófono y primer arranque: SPEC 06.
- Medidor de volumen en la pestaña Audio, vaciar el historial e iniciar con Windows. La persona los dejó fuera de M4 en SPEC 04.
- Reordenar los reemplazos del diccionario.
- Importar o exportar el diccionario.
- Borrar una sola entrada del historial, o buscar en él.
- Avisar en la píldora que se grabó con otro micrófono.
- Un botón para restaurar los ajustes por defecto.
- Poner mayúscula después de un salto de línea.
- Pruebas con WebdriverIO: M5.
- Aspecto y atajos de la ventana en macOS. En M4, macOS solo compila y pasa las pruebas en la CI.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. El formato de `settings.json` y `history.json` no cambia (ADR 0015).

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `crates/dicta-core/src/dictionary.rs` | Limpieza alrededor de los saltos de línea |
| `crates/dicta-core/tests/dictionary.rs` y `session.rs` | Pruebas nuevas, y textos esperados sin puntuación suelta |
| `crates/dicta-adapters/src/whisper.rs` | `SharedTranscriber` |
| `crates/dicta-adapters/src/audio.rs` | `input_device_names` |
| `crates/dicta-adapters/tests/audio.rs` | Prueba de la lista de micrófonos |
| `apps/desktop/src-tauri/src/state.rs` | `Runtime`, `LoadedModel`, `restarting` y `wait_change` |
| `apps/desktop/src-tauri/src/restart.rs` | `restart_step` y reinicio de la sesión |
| `apps/desktop/src-tauri/src/settings.rs` | Comandos de ajustes, payloads y `SettingsError` |
| `apps/desktop/src-tauri/src/history.rs` | Comandos `recent_history` y `copy_text` |
| `apps/desktop/src-tauri/src/settings_window.rs` | Crear, mostrar y enfocar la ventana `settings` |
| `apps/desktop/src-tauri/src/hotkey.rs` | `validate_choice` e `is_available` |
| `apps/desktop/src-tauri/src/tray.rs` | Historial y Ajustes activos |
| `apps/desktop/src-tauri/src/main.rs` | Comandos nuevos, y `start_dictation` recibe el modelo ya cargado |
| `apps/desktop/src-tauri/capabilities/default.json` | Suma la ventana `settings` |
| `apps/desktop/src/main.tsx` y `App.tsx` | Eligen la píldora o los ajustes según la etiqueta de la ventana |
| `apps/desktop/src/ipc/commands.ts` | Comandos de ajustes e historial, y sus tipos |
| `apps/desktop/src/ipc/events.ts` | Evento `settings:open-tab` |
| `apps/desktop/src/viewmodels/useSettings.ts` | ViewModel de los ajustes |
| `apps/desktop/src/viewmodels/useHistory.ts` | ViewModel del historial |
| `apps/desktop/src/viewmodels/hotkeyCapture.ts` | Captura del atajo y su texto visible, como funciones puras |
| `apps/desktop/src/viewmodels/dictionaryForm.ts` | Validación y conversión del salto de línea, como funciones puras |
| `apps/desktop/src/components/settings/` | `SettingsWindow.tsx`, `GeneralTab.tsx`, `AudioTab.tsx`, `DictionaryTab.tsx`, `HistoryTab.tsx` y `Settings.css` |
| `apps/desktop/src/components/Pill.css` | Sus estilos globales solo aplican a la ventana `pill` |

No hay dependencias nuevas en Rust ni en la interfaz.

**Saltos de línea en el diccionario** (`dictionary.rs`):

- La regla aplica cuando `to` no está vacío y todos sus caracteres son `\n`. Los demás reemplazos no cambian.
- Antes de la frase se quitan los espacios y los signos `,` `;` `:`. Los signos `.` `?` `!` `…` se conservan, porque cierran la frase anterior.
- Después de la frase se quitan los espacios y los signos `.` `,` `;` `:` `…`.
- La limpieza nunca quita un `\n`, así que dos frases seguidas dan dos saltos.

| Texto de Whisper | Resultado con «punto y aparte» → `\n` |
| --- | --- |
| `Hola. Punto y aparte. Adiós` | `Hola.\nAdiós` |
| `Hola, punto y aparte, adiós` | `Hola\nadiós` |
| `¿Vienes? Punto y aparte. Avisa` | `¿Vienes?\nAvisa` |
| `Hola. Punto y aparte.` | `Hola.\n` |

**Modelo compartido** (`whisper.rs`):

```rust
#[derive(Clone)]
pub struct SharedTranscriber(Arc<WhisperTranscriber>);
impl Transcriber for SharedTranscriber { /* delega en WhisperTranscriber */ }
```

**Estado de la app** (`state.rs`):

```rust
pub struct LoadedModel { pub choice: ModelChoice, pub transcriber: SharedTranscriber }
pub struct Runtime { pub session: Option<DictationSession>, pub model: Option<LoadedModel> }

impl AppState {
    pub fn runtime(&self) -> &Mutex<Runtime>;                 // sustituye a session()
    pub fn restarting(&self) -> Option<AppStatus>;            // Paused o Unavailable pasa a Starting
    pub fn snapshot(&self) -> (AppStatus, u64);               // estado y número de cambios
    pub fn wait_change(&self, seen: u64) -> (AppStatus, u64); // bloquea hasta que haya un cambio nuevo
}
```

- `wait_change` usa una `Condvar` y un contador de cambios. Así no se pierde un cambio que va y vuelve, como `Ready` → `Busy` → `Ready`.
- `start_dictation` recibe `&mut Option<LoadedModel>`. Reutiliza el modelo si `choice` coincide con los ajustes; si no, lo carga y lo guarda ahí.
- El modelo se conserva aunque falle el atajo. Al elegir otro, no se vuelve a cargar.

**Reinicio de la sesión** (`restart.rs`):

```rust
pub enum RestartStep { Wait, Pause, Restart, Abort }
pub fn restart_step(status: AppStatus) -> RestartStep;
```

| `AppStatus` | Paso | Por qué |
| --- | --- | --- |
| `Ready` | `Pause` | Una sesión en pausa ignora el atajo: no puede empezar un dictado mientras se reinicia. |
| `Busy`, `Starting` | `Wait` | Espera a que termine el dictado, con su historial y su pegado (RNF-08). |
| `Paused`, `Unavailable(_)` | `Restart` | No hay ningún dictado en curso. |
| `Quitting` | `Abort` | La app se cierra. El cambio ya está guardado. |

Orden de un cambio, igual para los cuatro comandos `set_*`:

1. Toma el candado de `Runtime`. Así los cambios se aplican de uno en uno.
2. Lee los ajustes del disco y cambia un solo campo. Si no cambia nada, termina.
3. Solo en `set_hotkey`: valida el atajo y comprueba que esté libre. Si falla, devuelve el error sin guardar ni tocar la sesión.
4. Guarda los ajustes. Si falla, devuelve el error sin tocar la sesión.
5. Repite `restart_step` con cada cambio de estado hasta llegar a `Restart` o `Abort`.
6. Pasa a `Starting`, suelta la sesión anterior y arranca la nueva con `start_dictation`.
7. Si la app estaba en pausa al empezar, vuelve a pausar la sesión nueva.

- Los comandos corren fuera del hilo principal, con `spawn_blocking`, porque pueden esperar a que termine un dictado. El hilo principal sigue sin esperar nunca ese candado (ADR 0020).
- Si el arranque falla, la app pasa a `Unavailable` con el motivo. La píldora solo avisa si el motivo es distinto del anterior.

**Atajo** (`hotkey.rs`):

```rust
pub fn validate_choice(hotkey: &Hotkey) -> Result<Shortcut, SettingsError>;
pub fn is_available(app: &AppHandle, shortcut: Shortcut) -> bool; // lo registra y lo suelta
```

- Un atajo elegido en la ventana lleva `Ctrl`, `Alt` o `Win` más otra tecla, o es una tecla F1 a F24, con o sin modificadores. `Shift` con una letra no basta.
- Esa regla no aplica al atajo que ya está en `settings.json`: se sigue leyendo como hasta ahora.
- Si el atajo elegido es el mismo que ya está registrado, no se comprueba ni se reinicia nada. Se comparan los `Shortcut`, no los textos.

**Comandos de Tauri:**

| Comando | Devuelve |
| --- | --- |
| `get_settings()` | `SettingsPayload` |
| `set_hotkey(hotkey)`, `set_mode(mode)`, `set_microphone(microphone)`, `set_dictionary(dictionary)` | `SettingsPayload` ya aplicado |
| `list_microphones()` | Nombres de los micrófonos conectados, sin repetir |
| `recent_history()` | Hasta 20 `HistoryPayload`, el más reciente primero |
| `copy_text(text)` | Nada. Escribe en el portapapeles con `ArboardClipboard`. |

```ts
export interface SettingsPayload {
  hotkey: string; // "Ctrl+Alt+Space"
  mode: "hold" | "toggle";
  microphone: string | null; // null: predeterminado del sistema
  dictionary: { from: string; to: string }[];
}

export type SettingsError =
  "hotkeyInvalid" | "hotkeyTaken" | "storage" | "startFailed";
```

- `startFailed` significa que el cambio se guardó, pero el dictado que funcionaba ya no arrancó. Si ya estaba sin dictado por el mismo motivo, el comando no devuelve error.
- `SettingsPayload` no lleva el modelo. SPEC 06 lo agrega.

**Ventana** (`settings_window.rs`):

| Propiedad | Valor |
| --- | --- |
| Etiqueta y título | `settings`, `dicta-me` |
| Tamaño inicial y mínimo | 720 × 560 y 600 × 440 px lógicos, centrada |
| Página | `index.html?tab=general` o `index.html?tab=history` |

```rust
pub enum SettingsTab { General, History }
pub fn open(app: &AppHandle, tab: Option<SettingsTab>);
```

- `open` crea la ventana en un hilo aparte. En Windows, crearla dentro de un evento del menú o de un comando síncrono bloquea la app.
- La ventana se crea oculta y se muestra cuando termina de cargar la página, para evitar un destello blanco.
- Si ya existe, `open` la restaura, la enfoca y emite `settings:open-tab` con `{ "tab": "history" }`. Con `None` no cambia de pestaña. Una ventana nueva con `None` abre General.
- En `Quitting` no hace nada.
- La ventana oculta de la píldora mantiene viva la app al cerrar los ajustes.

**Quién abre la ventana:**

| Origen | Pestaña |
| --- | --- |
| Ajustes, en la bandeja | General |
| Historial, en la bandeja | Historial |
| Arranque con el atajo ocupado | General |
| Segunda copia de dicta-me | La que esté abierta, o General |

**Bandeja** (`tray.rs`): Historial y Ajustes se activan en todos los estados menos `Quitting`, igual que Salir. El campo `quit_enabled` de `TrayView` pasa a llamarse `actions_enabled` y controla las tres opciones.

**Captura del atajo** (`hotkeyCapture.ts`):

- «Cambiar» empieza la captura. Las teclas pulsadas se ven al momento.
- El atajo se envía al soltar la tecla principal, no al pulsarla. Así el atajo nuevo no empieza a grabar mientras todavía está presionado.
- Esc sola, o perder el foco, cancela la captura y conserva el atajo anterior.
- La tecla sale de `KeyboardEvent.code` sin los prefijos `Key` y `Digit`: `Space`, `D`, `1`, `F9`.
- El atajo se muestra con la tecla en español cuando tiene nombre propio, por ejemplo `Ctrl+Alt+Espacio`.

**Formulario del diccionario** (`dictionaryForm.ts`):

- Un campo de una línea no puede guardar `\n`. En el formulario y en la lista el salto se ve como `⏎`, y se convierte en `\n` al guardar.
- El botón «Salto de línea» inserta `⏎` donde está el cursor del campo «Reemplazar por».
- Se quitan los espacios del principio y del final de los dos campos.
- Las entradas nuevas van al final. Editar conserva la posición.

**Textos:**

| Lugar | Texto |
| --- | --- |
| General, modo | `Mantener para hablar` y `Pulsar para empezar y terminar` |
| General, capturando | `Pulsa el nuevo atajo. Esc para cancelar` |
| General, atajo ocupado al arrancar | `Otra app usa este atajo. Elige otro para poder dictar` |
| `hotkeyInvalid` | `Usa Ctrl, Alt o Win con otra tecla, o una tecla F1 a F24` |
| `hotkeyTaken` | `Otra app ya usa ese atajo. Elige otro` |
| `storage` | `No se pudieron guardar los ajustes` |
| `startFailed` | `El cambio se guardó, pero el dictado no pudo iniciar` |
| Cambio que tarda más de 500 ms | `Se aplicará al terminar el dictado en curso` |
| Audio, sin elección | `Predeterminado del sistema` |
| Audio, micrófono ausente | `{nombre} (no conectado)` y `Mientras tanto se usa el predeterminado del sistema` |
| Diccionario, vacío | `Todavía no hay reemplazos. Por ejemplo: «punto y aparte» por un salto de línea, o «dicta mi» por «dicta-me»` |
| Diccionario, `from` vacío | `Escribe la palabra o frase que dictas` |
| Diccionario, `to` vacío | `Escribe el texto que la reemplaza` |
| Diccionario, repetida | `Esa frase ya está en el diccionario` |
| Historial, vacío | `Todavía no hay dictados` |
| Historial, nota | `Se guardan los últimos 20 textos en este equipo. El audio nunca se guarda` |
| Historial, botón | `Copiar`, y `Copiado` durante 2 segundos |
| Historial, error al copiar | `No se pudo copiar` |

- Mientras se aplica un cambio, los controles que guardan quedan desactivados.
- Si un cambio falla, el control vuelve al valor guardado y el error se ve junto a él.
- La lista de micrófonos se vuelve a leer al abrir la pestaña Audio y cuando la ventana recupera el foco.
- El historial se vuelve a leer con cada `session:history-added`. El evento sale después de guardar la entrada.
- La ventana sigue el tema claro u oscuro del sistema, con los colores de la píldora.
- Las pestañas se recorren con el teclado (`role="tablist"`), y todo control tiene una etiqueta visible.

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-05-ajustes-e-historial` y un solo PR hacia `master`. Cada paso es un commit con el patrón que usa la persona en las ramas de spec, por ejemplo `Modulo 4 | Step 1 implemented`. El título del PR sigue Conventional Commits y lleva los IDs.

Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan estos comandos:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo deny check`
- `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test`

Las pruebas de `src-tauri` van dentro de sus módulos, como en SPEC 04.

**Pasos:**

1. **Saltos de línea en el diccionario.**
   - Agregar la limpieza a `dictionary.rs`.
   - Actualizar los textos esperados de las pruebas que hoy aceptan la puntuación suelta, en `dictionary.rs` y `session.rs`.
   - Crear `docs/adr/0021-saltos-de-linea-del-diccionario.md`, que completa el ADR 0009.

   Pruebas en `crates/dicta-core/tests/dictionary.rs`:
   - `rf11_line_break_removes_attached_punctuation`: recorre las cuatro filas de la tabla.
   - `rf11_consecutive_line_breaks_are_kept`
   - `rf11_other_replacements_keep_punctuation`

   Verificación: `cargo llvm-cov -p dicta-core --fail-under-lines 70` pasa.
2. **Reinicio de la sesión.**
   - Crear `SharedTranscriber`, `Runtime`, `LoadedModel` y `restart.rs`.
   - `start_dictation` recibe el modelo cargado. El arranque, la pausa y la salida usan `runtime()`.
   - Crear `docs/adr/0022-ajustes-en-marcha.md`.

   Pruebas en `state.rs` y `restart.rs`:
   - `rf07_restart_step_for_every_status`
   - `rf07_wait_change_sees_a_status_that_goes_and_returns`
   - `rf07_restarting_only_from_paused_or_unavailable`
   - `rf07_quitting_wakes_a_waiting_restart`

   Verificación: con `tauri dev`, dictar, pausar, activar y salir funcionan igual que en SPEC 04.
3. **Ventana e Historial.**
   - Crear `settings_window.rs`, `history.rs`, `SettingsWindow.tsx`, `HistoryTab.tsx` y `useHistory.ts`.
   - `main.tsx` pone la etiqueta de la ventana en el elemento raíz, y `Pill.css` limita a `pill` sus estilos globales.
   - Activar Historial en la bandeja. Ajustes sigue desactivado hasta el paso 4.
   - Crear `docs/adr/0023-ventana-de-ajustes.md`.

   Pruebas en `history.rs`: `rf09_history_payload_keeps_order_and_limit`.

   Pruebas con Vitest:
   - `rf09_shows_full_texts_with_date_newest_first`
   - `rf09_reloads_when_a_dictation_is_added`
   - `rf09_copies_the_whole_text_and_confirms`
   - `rf09_shows_empty_history_message`
   - `rf05_pill_window_does_not_render_settings`

   Verificación: con `tauri dev`, Historial abre la ventana, un dictado nuevo aparece arriba y Copiar lo deja en el portapapeles.
4. **Pestaña General.**
   - Crear `settings.rs` con `get_settings`, `set_hotkey` y `set_mode`. Agregar `validate_choice` e `is_available`.
   - Crear `GeneralTab.tsx`, `useSettings.ts` y `hotkeyCapture.ts`. Activar Ajustes en la bandeja.
   - Completar el ADR 0023 con la captura del atajo.

   Pruebas en `hotkey.rs`, `settings.rs` y `tray.rs`:
   - `rf07_accepts_hotkeys_with_modifier_or_function_key`
   - `rf07_rejects_hotkeys_that_would_block_typing`: `D`, `Shift+D` y `Space`.
   - `rf07_maps_settings_to_payload`
   - `rf07_maps_settings_errors_to_names`
   - `rf06_tray_view_for_every_status`, con el campo nuevo.

   Pruebas con Vitest:
   - `rf07_captures_hotkey_on_key_release`
   - `rf07_escape_and_blur_cancel_capture`
   - `rf07_shows_error_and_keeps_previous_hotkey`
   - `rf07_shows_hotkey_in_spanish`
   - `rf10_changes_dictation_mode`
   - `rf07_disables_controls_while_applying`
   - `rf07_explains_the_wait_after_half_a_second`

   Verificación: con `tauri dev`, cambiar el atajo y el modo funciona en el siguiente dictado, sin reiniciar la app.
5. **Pestaña Audio.**
   - Agregar `input_device_names` a `audio.rs`, y los comandos `list_microphones` y `set_microphone`.
   - Crear `AudioTab.tsx`.

   Prueba en `crates/dicta-adapters/tests/audio.rs`: `rf02_lists_input_devices_without_repeats`, con `#[ignore]` porque necesita micrófono.

   Pruebas con Vitest:
   - `rf07_changes_microphone`
   - `rf07_keeps_missing_microphone_as_not_connected`
   - `rf07_reloads_microphones_on_window_focus`

   Verificación: con dos micrófonos, el dictado usa el elegido. Al desconectarlo, aparece como «(no conectado)» y el dictado sigue con el predeterminado.
6. **Pestaña Diccionario.**
   - Agregar el comando `set_dictionary`. Crear `DictionaryTab.tsx` y `dictionaryForm.ts`.

   Pruebas con Vitest:
   - `rf11_adds_edits_and_deletes_replacements`
   - `rf11_line_break_button_inserts_at_the_cursor`
   - `rf11_converts_line_break_symbol_when_saving`
   - `rf11_rejects_empty_and_repeated_phrases`
   - `rf11_shows_examples_when_empty`

   Verificación: con «punto y aparte» → salto de línea, dictar «Hola, punto y aparte, adiós» en Bloc de notas pega dos líneas sin puntuación suelta entre ellas.
7. **Atajo ocupado, segunda copia y documentación.**
   - El arranque con el atajo ocupado y la segunda copia abren la ventana.
   - La pestaña General pide `startup_notice` al cargar y muestra el motivo.
   - En la especificación:
     - Sección 5: qué abre la ventana, y las pestañas de este spec.
     - Diagrama 6.1: los comandos de ajustes guardan en los repositorios y reinician la sesión, y la bandeja abre la ventana.
     - Sección 9: SPEC 06 suma la parte de RF-07 que falta, el modelo.
   - En el README, una sección corta sobre la ventana de ajustes.
   - Completar los ADR 0022 y 0023.

   Pruebas:
   - `rf07_only_a_new_failure_is_notified`, en `restart.rs`.
   - Con Vitest: `rf07_general_tab_explains_busy_hotkey` y `rf07_open_tab_event_changes_tab`.

   Verificación: con el atajo ocupado, la app abre General; al elegir otro atajo, el dictado funciona sin reiniciar. `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

Las pruebas a mano usan `pnpm --dir apps/desktop tauri dev`. En la PC de desarrollo otra app ocupa Ctrl+Alt+Espacio, y eso sirve para probar el atajo ocupado.

**Ventana:**

- [x] Ajustes abre la ventana en General, e Historial la abre en Historial.
- [x] Con la ventana abierta, elegir otra opción de la bandeja cambia de pestaña y no abre una segunda ventana.
- [x] Cerrar la ventana no cierra la app: el atajo sigue dictando.
- [x] La ventana sigue el tema claro u oscuro de Windows y no muestra un destello blanco al abrirse.
- [x] Todas las pestañas se pueden usar solo con el teclado.
- [x] La píldora se ve y se comporta igual que en SPEC 04.

**General (RF-07, RF-10):**

- [x] Cambiar el atajo funciona en el siguiente dictado, y el atajo anterior deja de grabar.
- [x] Elegir un atajo que usa otra app muestra «Otra app ya usa ese atajo. Elige otro», y el anterior sigue funcionando.
- [x] Pulsar solo una letra muestra «Usa Ctrl, Alt o Win con otra tecla, o una tecla F1 a F24».
- [x] Esc cancela la captura y conserva el atajo.
- [x] Al elegir un atajo nuevo no empieza ninguna grabación.
- [x] En modo alternar, una pulsación empieza a grabar y otra termina. Al volver a mantener, se graba solo mientras se presiona.
- [x] Los cambios siguen ahí después de cerrar y abrir la app.

**Audio (RF-07):**

- [x] La lista muestra «Predeterminado del sistema» y los micrófonos conectados.
- [x] El dictado usa el micrófono elegido.
- [x] Un micrófono elegido y desconectado aparece como «(no conectado)», y el dictado usa el predeterminado.

**Diccionario (RF-11):**

- [x] Agregar, editar y borrar un reemplazo cambia el siguiente dictado.
- [x] «punto y aparte» con el botón «Salto de línea» pega un salto sin puntuación suelta en Bloc de notas.
- [x] No se puede guardar una frase vacía, un reemplazo vacío ni una frase repetida, aunque cambien las mayúsculas.

**Historial (RF-09):**

- [x] Muestra los últimos 20 textos completos con fecha y hora, el más reciente arriba.
- [x] Un dictado nuevo aparece sin volver a abrir la ventana.
- [x] Copiar deja el texto completo en el portapapeles y el botón dice «Copiado» durante 2 segundos.

**Ajustes en marcha (RNF-08):**

- [x] Un cambio hecho mientras se transcribe se aplica al terminar: el texto se pega y se guarda en el historial.
- [x] Un cambio hecho mientras se graba en modo alternar no corta la grabación.
- [x] Un cambio en pausa conserva la pausa.
- [x] Cambiar un ajuste no vuelve a cargar el modelo: en reposo, se aplica en menos de 1 segundo.
- [x] Salir mientras un cambio espera pega el texto y cierra la app.

**Arranque y segunda copia:**

- [x] Con el atajo ocupado, la píldora avisa y se abre General con «Otra app usa este atajo. Elige otro para poder dictar».
- [x] Al elegir un atajo libre, el icono recupera el color y el dictado funciona sin reiniciar la app.
- [x] Abrir dicta-me por segunda vez muestra «dicta-me ya está abierto» y abre la ventana.

**Código, pruebas y documentación:**

- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] En `crates/dicta-core/src/` solo cambia `dictionary.rs`.
- [x] `package.json` y los `Cargo.toml` no suman dependencias.
- [x] El formato de `settings.json` y `history.json` no cambia.
- [x] Las secciones 5, 6.1 y 9 de `docs/especificacion.md` y `README.md` reflejan este spec.
- [x] `docs/adr/` contiene los ADR `0021` a `0023`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR, que cita RF-07, RF-09, RF-10, RF-11 y RNF-08.

## 6. Decisiones

**Elegidas por la persona:**

- **Sí:** cada cambio se guarda y se aplica al instante. No hay cambios sin guardar al cerrar la ventana.
- **No:** un botón Guardar, ni un guardado aparte para el diccionario.
- **Sí:** el atajo se elige pulsando la combinación.
- **No:** casillas con una lista de teclas, ni una lista de atajos fijos.
- **Sí:** limpiar la puntuación solo cuando el reemplazo es un salto de línea.
- **No:** limpiar en todo reemplazo sin letras, que puede borrar puntuación correcta, ni dejar el punto suelto.
- **Sí:** un botón «Salto de línea», que se ve como `⏎`.
- **No:** un campo de varias líneas, donde un salto parece un campo vacío, ni escribir `\n`.
- **Sí:** CSS propio y controles nativos de HTML.
- **No:** Fluent UI React ni Radix. Son dependencias grandes o varias para cuatro pestañas con pocos controles.
- **Sí:** con el atajo ocupado al arrancar, se abre la ventana en General.
- **Sí:** la pestaña Modelo no aparece hasta SPEC 06.
- **No:** mostrarla desactivada, ni un selector sin descarga.
- **Sí:** el historial muestra cada texto completo.
- **No:** un resumen que se expande.
- **Sí:** un micrófono ausente se conserva como «(no conectado)» y se vuelve a usar al reconectarlo.
- **No:** borrar la elección, ni avisar en la píldora.
- **Sí:** el diccionario empieza vacío, con dos ejemplos de texto.
- **No:** traer «punto y aparte» ya creado.
- **Sí:** agregar, editar y borrar reemplazos, sin reordenarlos.
- **Sí:** una segunda copia también abre la ventana.

**Técnicas, con la opción más simple que respeta la especificación:**

- **Sí:** pausar la sesión antes de reiniciarla. Es la única forma de asegurar que no empieza un dictado a la mitad, y el núcleo ya lo ofrece.
- **No:** un método `update_settings` en el núcleo. SPEC 04 ya lo descartó.
- **Sí:** comprobar que el atajo está libre antes de guardar. Si no lo está, no hay nada que deshacer.
- **No:** guardar, reiniciar y volver a los ajustes anteriores si falla.
- **Sí:** un comando por ajuste. Dos cambios seguidos no se pisan, porque cada uno cambia un solo campo.
- **Sí:** `SharedTranscriber` en `dicta-adapters`. El núcleo no necesita saber que el modelo se comparte.
- **Sí:** crear la ventana al abrirla y destruirla al cerrarla. En reposo no gasta memoria (RNF-05).
- **No:** definirla oculta en `tauri.conf.json`, como la píldora.
- **Sí:** una sola página para las dos ventanas, que elige por la etiqueta. No cambia la compilación de Vite.
- **Sí:** `list_microphones` y `copy_text` usan funciones de `dicta-adapters` sin un puerto nuevo. La sesión no las necesita, y la interfaz sigue sin tocar librerías de sistema. El ADR 0023 lo registra.
- **Sí:** el punto anterior a la frase se conserva y la coma no. El punto cierra la frase; la coma la puso Whisper porque creyó que continuaba.
- **No:** aceptar un reemplazo vacío. Borraría palabras del dictado sin que se note.
- **Sí:** durante la captura, el atajo actual sigue activo. Pulsarlo empieza un dictado normal; suspenderlo pediría otro estado más en la sesión.
- **Sí:** commits con el patrón `Modulo 4 | Step N implemented`, como en SPEC 04. La rama y el PR distinguen los dos specs.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Un dictado empieza justo cuando se reinicia la sesión, se pierde el audio y la píldora se queda en «Escuchando». | La sesión solo se suelta en pausa. `restart_step` y `wait_change` se prueban sin sesión real. |
| El hilo que reinicia espera un estado que ya pasó y la ventana queda bloqueada. | `wait_change` cuenta los cambios. `Quitting` también lo despierta. |
| Una grabación olvidada en modo alternar deja el cambio esperando. | La ventana explica la espera, y la grabación se corta a los 5 minutos (ADR 0011). |
| Crear la ventana desde el menú de la bandeja congela la app en Windows. | `open` siempre la crea en un hilo aparte. |
| Los estilos de la píldora, que son globales, dejan la ventana de ajustes transparente o sin desplazamiento. | El paso 3 los limita a la ventana `pill`. |
| Windows o WebView2 se quedan con algunas combinaciones, como Win+L o Alt+Espacio, y la captura no las recibe. | Perder el foco cancela la captura. La persona elige otra combinación. |
| En un teclado en español, Ctrl+Alt equivale a AltGr. Un atajo como Ctrl+Alt+Q impide escribir `@`. | Se acepta: el atajo por defecto usa Espacio, que no tiene símbolo con AltGr. El README lo advierte. |
| El icono de la bandeja se ve gris un instante al aplicar un cambio. | Se acepta. Dura lo que tarda el reinicio, y confirma que algo cambió. |
| La limpieza quita puntuación que la persona quería después de un salto. | Solo aplica a reemplazos que son únicamente saltos de línea. Las reglas son dos listas de signos en `dictionary.rs`. |
| Un diccionario largo supera el límite del prompt inicial de Whisper y algunos términos no ayudan a reconocer. | Los reemplazos se aplican igual. Si pasa con diccionarios reales, se limita en un spec propio. |
| La ventana toma el foco al arrancar con el atajo ocupado y corta lo que la persona escribía. | Solo ocurre si no se puede dictar, y en el momento en que la persona abre la app. |
| Dos micrófonos con el mismo nombre no se pueden distinguir. | Se acepta. El adaptador usa el primero, como hasta ahora (ADR 0013). |

## Lo que **no** está en este spec

- Pestaña Modelo, descarga de modelos, prueba de micrófono y primer arranque (SPEC 06).
- Medidor de volumen, vaciar el historial e iniciar con Windows.
- Reordenar, importar o exportar el diccionario.
- Borrar o buscar entradas del historial.
- Aviso en la píldora cuando se graba con otro micrófono.
- Restaurar los ajustes por defecto.
- Pruebas de extremo a extremo (M5).
- Aspecto y atajos de la ventana en macOS.

Cada uno de estos temas, si llega, va en su propio spec.
