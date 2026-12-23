# SPEC 04 — M4 · Píldora y bandeja

> **Estado:** Implementado
> **Depende de:** SPEC 02, SPEC 03
> **Fecha:** 2026-12-15
> **Requerimientos:** RF-05, RF-06, RNF-08
> **Objetivo:** Sustituir la ventana provisional por una píldora flotante que muestra el estado del dictado y un icono en la bandeja para pausar, activar y salir.

## 1. Por qué existe este spec

La puerta de latencia pasó en M3 con una mediana de 2.85 s, así que M4 puede empezar (sección 9 de la especificación).

M4 cubre siete requerimientos y toca la interfaz, la sesión, la red y el primer arranque. La persona eligió dividirlo en tres specs:

| Spec | Contenido | Requerimientos |
| --- | --- | --- |
| SPEC 04 (este) | Píldora, bandeja e instancia única | RF-05, RF-06 |
| SPEC 05 | Ventana de ajustes, historial, diccionario y modo alternar | RF-07, RF-09, RF-10, RF-11 |
| SPEC 06 | Descarga de modelos, pestaña Modelo y primer arranque | RF-08 |

La especificación deja abiertos varios puntos que este spec cierra:

- Ningún puerto del núcleo entrega el nivel de audio que necesita la onda de la píldora (ADR 0018).
- La píldora se muestra sobre la app donde se va a pegar y no puede quitarle el foco (ADR 0019).
- La especificación no dice cuánto dura un error en la píldora ni en qué monitor aparece (ADR 0019).
- La app queda sin ventana principal, así que necesita otra forma de avisar que no puede dictar (ADR 0019).
- Hoy el modelo se carga en el hilo principal, y nadie cierra la sesión al salir (ADR 0020).

## 2. Alcance

**Entra:**

- Nivel de audio en `CpalAudioSource`, con un callback opcional, y el evento `audio:level`.
- Ventana `pill`: transparente, siempre encima, sin foco, sin icono en la barra de tareas y que deja pasar los clics.
- Píldora en React con los estados escuchando, transcribiendo, listo, error y aviso, según el tema claro u oscuro del sistema.
- Icono en la bandeja con el menú Pausar/Activar, Historial, Ajustes y Salir. Historial y Ajustes aparecen desactivados.
- Icono gris cuando la app está en pausa o no puede dictar, y un texto de estado al pasar el ratón.
- Arranque del dictado en un hilo aparte, para que la bandeja responda mientras carga el modelo.
- Salida ordenada: «Salir» espera a que termine el dictado en curso.
- Aviso en la píldora si el dictado no puede arrancar.
- Instancia única con `tauri-plugin-single-instance`, y el aviso «dicta-me ya está abierto» en la píldora.
- Borrar la ventana provisional, `useCoreVersion` y el comando `core_version`.
- Documentación: secciones 5, 6.1, 6.5 y 9 de la especificación, `CLAUDE.md` y `README.md`.
- Tres ADR en `docs/adr/`, del `0018` al `0020`.

**Fuera de alcance (para specs futuros):**

- Ventana de ajustes e historial, y activar sus opciones en el menú: SPEC 05.
- Aplicar ajustes con la app abierta. SPEC 05 lo hará reiniciando la sesión y reutilizando el modelo ya cargado.
- Cambiar el atajo desde la interfaz cuando está ocupado: SPEC 05. Hasta entonces se edita `settings.json`.
- Elegir el modo alternar desde la interfaz: SPEC 05. La píldora ya funciona en ese modo si se pone en `settings.json`.
- Descarga de modelos y primer arranque: SPEC 06. Hasta entonces los modelos se bajan a mano.
- Medidor de volumen de la prueba de micrófono: SPEC 06. Reutiliza el nivel de audio de este spec.
- Reintentar el arranque sin cerrar la app.
- Iniciar con Windows, vaciar el historial y medidor de volumen en la pestaña Audio. La persona los dejó fuera de M4.
- Tiempo transcurrido o cuenta regresiva en la píldora.
- Cancelar un dictado en curso.
- Icono propio de la app: M6.
- Píldora transparente y bandeja en macOS. En M4, macOS solo compila y pasa las pruebas en la CI.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. El código de `dicta-core` no cambia; solo suma una prueba.

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `crates/dicta-adapters/src/audio.rs` | `LevelMeter`, `level_from_rms` y `CpalAudioSource::with_level` |
| `crates/dicta-adapters/tests/audio.rs` | Pruebas del nivel de audio |
| `crates/dicta-core/tests/session.rs` | Prueba de la salida con un dictado en curso |
| `crates/dicta-core/src/lib.rs` | Comentario de `VERSION`, que ya no nombra la ventana provisional |
| `apps/desktop/src-tauri/src/main.rs` | Raíz de composición: plugins, estado, bandeja y arranque en un hilo |
| `apps/desktop/src-tauri/src/state.rs` | `AppState`, `AppStatus` y `StartFailure` |
| `apps/desktop/src-tauri/src/tray.rs` | Icono, menú y `tray_view` |
| `apps/desktop/src-tauri/src/pill.rs` | Posición de la píldora y comando `set_pill_visible` |
| `apps/desktop/src-tauri/src/notices.rs` | Avisos de la app y comando `startup_notice` |
| `apps/desktop/src-tauri/src/events.rs` | Evento `audio:level`, y aviso a la bandeja en cada cambio de estado |
| `apps/desktop/src-tauri/tauri.conf.json` | Ventana `pill` en lugar de la provisional |
| `apps/desktop/src-tauri/capabilities/default.json` | Permisos de la ventana `pill` |
| `apps/desktop/src-tauri/Cargo.toml` | Feature `tray-icon` de `tauri` y `tauri-plugin-single-instance` |
| `deny.toml` | `tauri-plugin-single-instance` en los `wrappers` de `tauri` |
| `apps/desktop/src/ipc/events.ts` | Nombres de los eventos y tipos de sus payloads |
| `apps/desktop/src/viewmodels/pillState.ts` | Estado de la píldora como función pura |
| `apps/desktop/src/viewmodels/usePill.ts` | ViewModel: eventos, temporizadores y visibilidad |
| `apps/desktop/src/components/Pill.tsx`, `Wave.tsx` y `Pill.css` | La píldora y su onda |
| `apps/desktop/src/App.tsx` | Solo muestra `<Pill />` |

Se borran `PlaceholderWindow.tsx`, `useCoreVersion.ts`, `useCoreVersion.test.ts` y `App.css`.

**Dependencia nueva.** `tauri-plugin-single-instance`, en la versión estable más reciente de la serie 2, fijada en `Cargo.lock`.

**Nivel de audio** (`audio.rs`):

```rust
pub type LevelCallback = Arc<dyn Fn(f32) + Send + Sync>; // nivel de 0.0 a 1.0
pub const LEVEL_FLOOR_DB: f32 = -55.0;   // este volumen o menos da 0.0
pub const LEVEL_CEILING_DB: f32 = -15.0; // este volumen o más da 1.0
pub const LEVELS_PER_SECOND: u32 = 20;

impl CpalAudioSource { pub fn with_level(self, on_level: LevelCallback) -> Self; }

pub fn level_from_rms(rms: f32) -> f32;
pub struct LevelMeter { /* tamaño de la ventana, suma de cuadrados y cuenta */ }
impl LevelMeter {
    pub fn new(sample_rate: u32) -> Self;
    pub fn push(&mut self, mono: &[f32], on_level: &dyn Fn(f32)); // una llamada por cada ventana de 50 ms
}
```

- `CpalAudioSource::new` no cambia. La CLI y las pruebas siguen sin nivel.
- `level_from_rms` convierte el RMS a decibelios y lo lleva de forma lineal al rango de 0.0 a 1.0.
- El callback de cpal llama a `on_level` después de soltar el candado de las muestras.
- Solo hay niveles entre `start` y `stop`, porque el micrófono está cerrado el resto del tiempo.
- El nivel es un número. El audio nunca sale del adaptador (RNF-03).

**Estado de la app** (`state.rs`):

```rust
pub enum StartFailure { ModelMissing, Hotkey, Other }
pub enum AppStatus { Starting, Ready, Busy, Paused, Unavailable(StartFailure), Quitting }
pub struct AppState { /* session: Mutex<Option<DictationSession>>, status: Mutex<AppStatus> */ }
```

- `AppStatus` sale de `SessionState`: `Idle` y `Error(_)` dan `Ready`; `Recording`, `Transcribing` e `Inserting` dan `Busy`; `Paused` da `Paused`.
- El hilo de arranque pasa a `Ready` solo si el estado sigue en `Starting`.
- `Quitting` es definitivo: ningún evento posterior lo cambia.
- `StartError` de `main.rs` suma la variante `Hotkey`, que viene de `CoreError::Hotkey`. `StartFailure` se obtiene de `StartError`.

**Bandeja** (`tray.rs`):

```rust
pub struct TrayView {
    pub tooltip: &'static str,
    pub toggle_label: &'static str,
    pub toggle_enabled: bool,
    pub quit_enabled: bool,
    pub gray_icon: bool,
}
pub fn tray_view(status: AppStatus) -> TrayView;
pub fn to_gray(rgba: &[u8]) -> Vec<u8>; // conserva la transparencia
```

| `AppStatus` | Texto al pasar el ratón | Opción | Activa | Icono |
| --- | --- | --- | --- | --- |
| `Starting` | `dicta-me: iniciando…` | Pausar | no | gris |
| `Ready` | `dicta-me: listo para dictar` | Pausar | sí | color |
| `Busy` | `dicta-me: dictando` | Pausar | no | color |
| `Paused` | `dicta-me: en pausa` | Activar | sí | gris |
| `Unavailable(ModelMissing)` | `dicta-me: sin dictado. Falta el modelo de voz` | Pausar | no | gris |
| `Unavailable(Hotkey)` | `dicta-me: sin dictado. El atajo no está disponible` | Pausar | no | gris |
| `Unavailable(Other)` | `dicta-me: sin dictado. No se pudo iniciar` | Pausar | no | gris |
| `Quitting` | `dicta-me: cerrando…` | Pausar | no | color |

- El menú lleva, en orden: Pausar/Activar, Historial, Ajustes, un separador y Salir. Se abre con clic izquierdo o derecho.
- Historial y Ajustes están siempre desactivados en este spec. Salir solo se desactiva en `Quitting`.
- El icono sale de `default_window_icon()`. La versión gris se calcula con `to_gray` al arrancar.
- La opción cambia cuando la sesión avisa `Paused` o `Idle`, no al hacer clic.

**Hilos:**

- `setup` crea la bandeja en `Starting` y lanza el hilo `dicta-arranque`, que llama a `start_dictation`.
- El hilo de arranque toma el candado de `session` hasta terminar. Si funciona, guarda la sesión; si falla, pasa a `Unavailable` y avisa.
- El hilo principal nunca espera ese candado: Pausar/Activar usa `try_lock`.
- Los cambios de la bandeja y de la píldora que pide la sesión se envían con `run_on_main_thread`, que no bloquea.
- «Salir» pasa a `Quitting` y lanza el hilo `dicta-salida`. Ese hilo toma el candado, suelta la sesión y llama a `app.exit(0)`.
- Soltar la sesión descarta una grabación en curso y espera a que termine la transcripción, con su historial y su pegado (RNF-08).

**Ventana de la píldora** (`tauri.conf.json` y `pill.rs`):

| Propiedad | Valor |
| --- | --- |
| `label` | `pill` |
| `width` × `height` | 420 × 64 px lógicos |
| `transparent`, `alwaysOnTop`, `skipTaskbar` | `true` |
| `decorations`, `shadow`, `resizable`, `visible`, `focus`, `focusable` | `false` |

```rust
pub const PILL_MARGIN: f64 = 24.0; // px lógicos sobre la barra de tareas
pub fn pill_position(work_area: PhysicalRect<i32, u32>, window: PhysicalSize<u32>, scale: f64) -> PhysicalPosition<i32>;
#[tauri::command]
fn set_pill_visible(app: AppHandle, visible: bool);
```

- `setup` activa `set_ignore_cursor_events(true)`, porque `tauri.conf.json` no tiene esa opción.
- `set_pill_visible(true)` calcula la posición en el monitor principal y muestra la ventana. Se recalcula cada vez, por si cambió el monitor o la escala.
- La ventana va abajo al centro del área de trabajo, sin tapar la barra de tareas.
- Solo la interfaz decide cuándo se ve la píldora, con ese comando.

**Eventos nuevos.** Los de la sesión no cambian (ADR 0017).

| Evento | Payload | Cuándo |
| --- | --- | --- |
| `audio:level` | `{ "level": 0.42 }` | 20 veces por segundo mientras graba |
| `app:notice` | `{ "notice": "modelMissing" }` | Al fallar el arranque o al abrir una segunda copia |

- `notice` es `"modelMissing"`, `"hotkeyUnavailable"`, `"startFailed"` o `"alreadyRunning"`.
- El comando `startup_notice` devuelve el aviso del arranque fallido, o `null`. La píldora lo pide al cargar, porque el evento puede salir antes de que ella escuche.
- En modo dev, la consola muestra `app:notice` igual que los eventos de la sesión. No muestra `audio:level`.
- El detalle del error, como la ruta del modelo, sigue saliendo en stderr.

**Estado de la píldora** (`pillState.ts`):

```ts
export type PillView =
  | { kind: "hidden" }
  | { kind: "listening"; levels: number[] } // los últimos 24 niveles
  | { kind: "transcribing" }
  | { kind: "done" }
  | { kind: "error"; message: string }
  | { kind: "info"; message: string };

export const DONE_MS = 1000;
export const MESSAGE_MS = 4000;
```

| Entrada | Píldora |
| --- | --- |
| `recording` | `listening`, con la onda vacía. Reemplaza cualquier mensaje y cancela su temporizador. |
| `audio:level` | Agrega el nivel a la onda si está en `listening`. Si no, se ignora. |
| `transcribing`, `inserting` | `transcribing` |
| `idle` después de `inserting` | `done` durante `DONE_MS` |
| `error` | `error` durante `MESSAGE_MS` |
| `idle` después de otro estado | Sin cambios: el mensaje de error sigue hasta que vence |
| `paused` | Sin cambios |
| Aviso | `error` o `info` durante `MESSAGE_MS`. Se ignora en `listening` y `transcribing`. |
| Vence el temporizador | `hidden` |

**Textos:**

| Origen | Tipo | Texto |
| --- | --- | --- |
| `listening` | normal | `Escuchando`, con la onda |
| `transcribing` | normal | `Transcribiendo` |
| `done` | normal | `Listo` |
| `microphone` | error | `No se pudo usar el micrófono` |
| `noSpeech` | error | `No se reconoció ninguna voz` |
| `transcription` | error | `No se pudo transcribir el audio` |
| `paste` | error | `No se pudo pegar. El texto está en el historial` |
| `modelMissing` | error | `Sin dictado: falta el modelo de voz` |
| `hotkeyUnavailable` | error | `Sin dictado: el atajo no está disponible` |
| `startFailed` | error | `Sin dictado: no se pudo iniciar` |
| `alreadyRunning` | info | `dicta-me ya está abierto` |

- El tema sale de `prefers-color-scheme`. Los errores llevan fondo rojo y texto blanco en los dos temas.
- El texto va en un elemento con `role="status"`.
- En `hidden`, el componente no dibuja nada ni deja animaciones corriendo (RNF-05).
- CSS propio en `Pill.css`, sin librerías.

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-04-pildora-y-bandeja` y un solo PR hacia `master`. Cada paso es un commit con el patrón que usa la persona en las ramas de spec, por ejemplo `Modulo 4 | Step 1 implemented`. El título del PR sigue Conventional Commits y lleva los IDs.

Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan estos comandos:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo deny check`
- `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test`

Las pruebas de `src-tauri` van dentro de sus módulos, en `#[cfg(test)] mod tests`, porque es un binario sin `lib.rs`.

**Pasos:**

1. **Nivel de audio.**
   - Agregar a `audio.rs` el nivel de audio de la sección 3.
   - Crear `docs/adr/0018-nivel-de-audio.md`.

   Pruebas en `crates/dicta-adapters/tests/audio.rs`:
   - `rf05_level_is_zero_in_silence`
   - `rf05_level_is_one_at_ceiling_or_above`
   - `rf05_level_grows_with_volume`
   - `rf05_level_meter_reports_20_levels_per_second`: 1 s a 48 kHz, en bloques de tamaño irregular, da 20 niveles.
   - `rf05_reports_levels_from_default_microphone`, con `#[ignore]` porque necesita micrófono.

   Verificación: `cargo test -p dicta-adapters` pasa, y la prueba del micrófono pasa con `--ignored` en esta PC.
2. **Estado de la app y arranque en un hilo.**
   - Crear `state.rs` y mover el arranque al hilo `dicta-arranque`.
   - Sumar la variante `Hotkey` a `StartError`.
   - `TauriSessionObserver` actualiza `AppStatus` con cada cambio de estado.
   - La ventana provisional sigue igual.

   Pruebas en `state.rs`:
   - `rf06_session_states_map_to_app_status`
   - `rf06_quitting_status_is_final`
   - `rf06_ready_does_not_overwrite_a_newer_status`
   - `rf01_classifies_start_errors`

   Verificación: con `tauri dev`, la ventana provisional aparece antes de que termine de cargar el modelo, y el dictado funciona igual que en M3.
3. **Bandeja.**
   - Agregar la feature `tray-icon` a `tauri`.
   - Crear `tray.rs` con el menú, el icono gris, la pausa y la salida ordenada.
   - En la especificación, la bandeja del diagrama 6.1 pasa de React a `src-tauri` y llama directo a la sesión. La sección 6.5 pone la bandeja en `src-tauri/`.
   - En `CLAUDE.md`, la línea de `apps/desktop/src-tauri` suma la bandeja y la ventana de la píldora.
   - Crear `docs/adr/0020-bandeja-y-ciclo-de-vida.md` con el arranque en un hilo, la bandeja y la salida.

   Pruebas en `tray.rs`:
   - `rf06_tray_view_for_every_status`: recorre las ocho filas de la tabla.
   - `rf06_gray_icon_keeps_transparency`

   Prueba en `crates/dicta-core/tests/session.rs`:
   - `rnf08_drop_finishes_dictation_in_progress`: con la compuerta del transcriptor falso, soltar la sesión guarda el texto en el historial y lo pega.

   Verificación: con `tauri dev`, Pausar hace que el atajo no grabe, Activar lo recupera y Salir cierra la app.
4. **Píldora en React.**
   - Crear `ipc/events.ts`, `pillState.ts`, `usePill.ts`, `Pill.tsx`, `Wave.tsx` y `Pill.css`. Todavía no se muestran en la app.

   Pruebas con Vitest, con `mockIPC`, `shouldMockEvents` y temporizadores falsos:
   - `rf05_shows_listening_with_wave_while_recording`
   - `rf05_keeps_last_24_levels`
   - `rf05_ignores_levels_when_not_listening`
   - `rf05_shows_transcribing_until_text_is_pasted`
   - `rf05_shows_done_for_one_second_after_paste`
   - `rf05_shows_every_session_error_for_four_seconds`
   - `rf05_idle_after_error_keeps_the_message`
   - `rf05_new_dictation_replaces_message_and_cancels_its_timer`
   - `rf05_shows_window_only_while_there_is_something_to_show`: revisa las llamadas a `set_pill_visible`.

   Verificación: `pnpm --dir apps/desktop test` pasa.
5. **Ventana de la píldora.**
   - Cambiar la ventana de `tauri.conf.json` y los permisos por los de `pill`. Crear `pill.rs`.
   - Conectar `with_level` con el evento `audio:level` en `main.rs` y `events.rs`.
   - `App.tsx` muestra `<Pill />`. Borrar la ventana provisional, su ViewModel, sus pruebas, `App.css` y `core_version`.
   - En la especificación:
     - Sección 5: monitor principal y duración de 4 s de los errores.
     - Diagrama 6.1: el nivel de audio llega del micrófono a los ViewModels.
   - Crear `docs/adr/0019-pildora-flotante.md`.

   Pruebas en `pill.rs` y `events.rs`:
   - `rf05_pill_is_centered_above_the_taskbar`
   - `rf05_pill_position_respects_scale_factor`
   - `rf05_pill_position_respects_monitor_offset`
   - `rf05_maps_level_to_payload`

   Verificación: con `tauri dev`, un dictado en Bloc de notas muestra «Escuchando», «Transcribiendo» y «Listo», y Bloc de notas nunca pierde el foco. **Si lo pierde, se aplica la mitigación de la sección 7 antes del paso 6.**
6. **Avisos al arrancar.**
   - Crear `notices.rs` con `app:notice` y `startup_notice`. La píldora muestra los avisos.
   - En la sección 5 de la especificación, la píldora también aparece si el dictado no puede arrancar.
   - Completar el ADR 0019 con los avisos.

   Pruebas:
   - `rf05_maps_notices_to_payload`, en `notices.rs`.
   - Con Vitest: `rf05_shows_startup_notice_on_load`, `rf05_shows_notice_event_for_four_seconds` y `rf05_ignores_notices_while_dictating`.

   Verificación: con el modelo renombrado, al arrancar la píldora muestra «Sin dictado: falta el modelo de voz» en rojo.
7. **Instancia única.**
   - Agregar `tauri-plugin-single-instance` y registrarlo antes que los demás plugins. Su callback envía el aviso `alreadyRunning`.
   - Sumar el plugin a los `wrappers` de `tauri` en `deny.toml`.
   - En la sección 9 de la especificación, M4 se desarrolla en los specs 04, 05 y 06.
   - En el README, la sección "Modelos" dice que se bajan a mano hasta SPEC 06.
   - Completar el ADR 0020 con la instancia única.

   Prueba con Vitest: `rf05_already_running_notice_is_not_an_error`.

   Verificación: abrir el ejecutable dos veces deja un solo icono en la bandeja y muestra «dicta-me ya está abierto». `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

Las pruebas a mano usan el atajo de `settings.json`. En la PC de desarrollo es Ctrl+Shift+Espacio, porque otra app ocupa Ctrl+Alt+Espacio.

**Píldora (RF-05), con `pnpm --dir apps/desktop tauri dev`:**

- [x] Al arrancar sin errores no se abre ninguna ventana, y la píldora no se ve hasta dictar.
- [x] Al mantener el atajo aparece «Escuchando» abajo al centro del monitor principal, por encima de la barra de tareas.
- [x] La onda sube al hablar y baja al callar.
- [x] Al soltar el atajo muestra «Transcribiendo». Después de pegar, muestra «Listo» durante 1 segundo y se oculta.
- [x] Durante un dictado completo en Bloc de notas y en Chrome, la app de destino nunca pierde el foco y el texto se pega donde estaba el cursor.
- [x] Un clic sobre la píldora llega a la ventana que está debajo.
- [x] La píldora no aparece en la barra de tareas ni en Alt+Tab.
- [x] Un dictado en silencio muestra «No se reconoció ninguna voz» en rojo durante 4 segundos.
- [x] Empezar otro dictado mientras se ve un error muestra «Escuchando» de inmediato.
- [x] Con Windows en tema claro la píldora es clara, y en tema oscuro es oscura.
- [x] Con `"mode": "toggle"` en `settings.json`, la píldora muestra los mismos estados.

**Bandeja (RF-06):**

- [x] El menú muestra Pausar, Historial, Ajustes y Salir. Historial y Ajustes están desactivados.
- [x] Después de Pausar, el atajo no graba, el icono es gris, el texto dice «dicta-me: en pausa» y el menú ofrece Activar.
- [x] Después de Activar, el atajo vuelve a grabar y el icono recupera el color.
- [x] Salir en reposo cierra la app y quita el icono de la bandeja.
- [x] Salir mientras se transcribe pega el texto, lo guarda en `history.json` y después cierra la app (RNF-08).

**Arranque e instancia única:**

- [x] Con el modelo renombrado, la píldora muestra «Sin dictado: falta el modelo de voz» durante 4 segundos y la bandeja queda gris con ese motivo.
- [x] Con un atajo ocupado por otra app, la píldora muestra «Sin dictado: el atajo no está disponible».
- [x] En los dos casos, Pausar está desactivado y Salir funciona.
- [x] Abrir dicta-me por segunda vez deja un solo icono en la bandeja, y la píldora muestra «dicta-me ya está abierto».

**Código, pruebas y documentación:**

- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] `crates/dicta-core/src/` solo cambia en el comentario de `VERSION`.
- [x] El repositorio ya no contiene `PlaceholderWindow`, `useCoreVersion` ni `core_version` fuera de `specs/` y `docs/`.
- [x] `deny.toml` suma `tauri-plugin-single-instance` a los `wrappers` de `tauri`, y `cargo deny check` pasa.
- [x] Las secciones 5, 6.1, 6.5 y 9 de `docs/especificacion.md`, `CLAUDE.md` y `README.md` reflejan este spec.
- [x] `docs/adr/` contiene los ADR `0018` a `0020`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR, que cita RF-05, RF-06 y RNF-08.

## 6. Decisiones

- **Sí:** M4 en tres specs, por decisión de la persona. Da PR pequeños y fáciles de revisar.
- **No:** M4 en dos specs, que era la recomendación, ni en uno solo como M3.
- **Sí:** los ajustes en marcha se aplicarán reiniciando la sesión y reutilizando el modelo cargado. Se decidió aquí y se implementa en SPEC 05.
- **No:** un método `update_settings` en el núcleo, ni pedir que se reinicie la app.
- **Sí:** el nivel de audio sale por un callback opcional del adaptador (ADR 0018). El núcleo no cambia, y SPEC 06 lo reutiliza en la prueba de micrófono.
- **No:** llevar el nivel por `AudioSource` y `SessionEvent`. Cambiaría una firma de la sección 6.4, los falsos de prueba y la CLI por un dato que solo dibuja la interfaz.
- **No:** una onda decorativa. No avisaría de un micrófono mudo.
- **Sí:** `with_level` aparte de `new`. La CLI y las pruebas no cambian.
- **Sí:** Historial y Ajustes aparecen desactivados hasta SPEC 05, por decisión de la persona. El menú ya tiene su forma final.
- **No:** conservar la ventana provisional, que era la recomendación. SPEC 05 construye la ventana y su manejo desde cero.
- **Sí:** la píldora muestra en rojo los fallos de arranque, por decisión de la persona. El motivo queda en el texto de la bandeja cuando la píldora se oculta.
- **No:** abrir una ventana con el motivo, que era la recomendación, ni una notificación de Windows.
- **Sí:** la píldora va siempre en el monitor principal, por decisión de la persona. Es lo más predecible.
- **No:** el monitor del ratón, que era la recomendación, ni el de la app activa, que necesita la API de Win32.
- **Sí:** los errores y los avisos duran 4 segundos, y un dictado nuevo los reemplaza.
- **No:** dejar el error hasta el siguiente dictado. La píldora deja pasar los clics y no se podría cerrar.
- **Sí:** la píldora sigue el tema del sistema, por decisión de la persona. Los errores son rojos en los dos temas.
- **No:** una píldora siempre oscura, que era la recomendación.
- **Sí:** CSS propio. SPEC 05 decide si la ventana de ajustes necesita una librería.
- **Sí:** el mensaje de pegado fallido remite al historial, no a Ctrl+V. Si lo que falla es escribir en el portapapeles, Ctrl+V pegaría otra cosa.
- **Sí:** «Transcribiendo» también cubre el estado `inserting`. Dura unos 250 ms, y un texto más solo parpadearía.
- **Sí:** un solo dueño de la visibilidad de la píldora, el ViewModel de React. Dibuja antes de mostrar la ventana, y sus tiempos se prueban con Vitest.
- **No:** mostrar la ventana desde Rust y ocultarla desde React. Dos dueños pueden contradecirse.
- **Sí:** la bandeja vive en Rust, en `src-tauri`. Funciona aunque la ventana web no haya cargado.
- **Sí:** el menú cambia con los eventos de la sesión, no con el clic. La sesión solo acepta la pausa en reposo, y el menú nunca dice algo falso.
- **Sí:** Pausar se desactiva mientras se dicta. El núcleo ignoraría el clic.
- **Sí:** icono gris en pausa y sin dictado, calculado a partir del icono de la app. Sirve igual con el icono propio de M6.
- **No:** mostrar la pausa en la píldora.
- **Sí:** «Salir» espera a que termine el dictado en curso (RNF-08). El texto todavía no está en el historial mientras se transcribe.
- **No:** salir de inmediato, ni esperar con un límite de 10 segundos. Las dos opciones pueden perder un dictado.
- **Sí:** una grabación en curso se descarta al salir. Es lo que ya hace `DictationSession` al soltarla.
- **Sí:** el modelo se carga en el hilo `dicta-arranque`. La bandeja responde desde el primer momento.
- **Sí:** instancia única con el plugin oficial de Tauri. Sin él, la segunda copia choca con el atajo y pone otro icono en la bandeja.
- **No:** cerrar la segunda copia en silencio. Parecería que la app no abre.
- **No:** iniciar con Windows, vaciar el historial ni medidor en la pestaña Audio. Ningún RF los pide, y la persona no los eligió.
- **Sí:** la ventana se define en `tauri.conf.json`, como la provisional. Tauri la crea antes de `setup`, y solo los clics necesitan código en Rust.
- **Sí:** commits con el patrón `Modulo 4 | Step N implemented`, como en M3. El PR sigue Conventional Commits.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Mostrar la píldora le quita el foco a la app de destino y el texto se pega en otro lado. tao usa `SW_SHOW` después de crear la ventana. | `focusable: false` pone `WS_EX_NOACTIVATE`. El paso 5 lo prueba a mano. Si falla, la ventana queda siempre visible y transparente, y React solo dibuja mientras se dicta. El ADR 0019 lo registra. |
| La ventana transparente muestra un destello blanco al aparecer. | React dibuja antes de llamar a `set_pill_visible`. Si sigue, se aplica la misma salida que en el riesgo anterior. |
| WebView2 pausa los dibujos de una ventana oculta y la píldora aparece con el contenido anterior. | Al ocultarse queda vacía, así que lo anterior es nada. El ViewModel no usa `requestAnimationFrame`. |
| Un candado entre el hilo principal, el de arranque y el de la sesión congela la app. | El hilo principal nunca espera el candado de la sesión, y la sesión solo usa `run_on_main_thread`. «Salir» suelta la sesión en otro hilo. |
| El aviso del arranque sale antes de que la píldora escuche. | La píldora pide `startup_notice` al cargar. |
| La persona trabaja en un monitor secundario y no ve la píldora. | Aceptado por la persona. Cambiar de monitor solo toca `pill.rs`. |
| El aviso de arranque dura 4 segundos y pasa inadvertido. | El icono gris y su texto conservan el motivo. SPEC 06 lo cambia por la pantalla de primer arranque. |
| Un dictado de varios minutos hace que Salir tarde, y parece que la app se colgó. | El menú desactiva Salir, el texto dice «cerrando…» y la píldora sigue en «Transcribiendo». |
| Los límites de -55 y -15 dB no sirven para todos los micrófonos, y la onda queda plana o saturada. | Son dos constantes. Se ajustan a mano en el paso 5 con el micrófono de esta PC. |
| El cambio en `audio.rs` alarga la fase «Detener» y la puerta de latencia tiene solo 0.15 s de margen. | El medidor solo corre con `with_level`, y la CLI no lo usa. El workflow `latency` corre en el PR. |
| `tauri dev` no arranca si hay otra copia de dicta-me abierta, porque comparten identificador. | La copia abierta muestra el aviso. Se cierra desde la bandeja antes de desarrollar. |
| Windows esconde el icono en el menú de iconos ocultos de la bandeja. | Es el comportamiento normal de Windows 11. El aviso de segunda copia confirma que la app corre. |

## Lo que **no** está en este spec

- Ventana de ajustes, historial, diccionario y cambio de atajo en marcha (SPEC 05).
- Activar Historial y Ajustes en el menú de la bandeja (SPEC 05).
- Descarga de modelos, pestaña Modelo, prueba de micrófono y primer arranque (SPEC 06).
- Reintentar el arranque sin cerrar la app.
- Iniciar con Windows, vaciar el historial y medidor en la pestaña Audio.
- Tiempo transcurrido en la píldora y cancelar un dictado.
- Icono propio de la app (M6).
- Comportamiento de la píldora y de la bandeja en macOS.

Cada uno de estos temas, si llega, va en su propio spec.
