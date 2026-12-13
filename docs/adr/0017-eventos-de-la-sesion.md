# 0017. Eventos de Tauri de la sesión de dictado

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RF-05, RF-09

## Contexto

El núcleo avisa cada cambio de estado y cada entrada nueva del historial por el puerto `SessionObserver` (sección 6.3 de la especificación). Su adaptador en `src-tauri` emite eventos de Tauri, y la píldora (RF-05) y el historial (RF-09) de M4 reaccionan a ellos. La especificación no fija:

- Los nombres de los eventos.
- La forma de sus payloads.
- Qué hace la app en M3, que todavía no tiene interfaz, cuando no puede dictar.

`dicta-core` no lleva serde (ADR 0015), así que sus tipos no se pueden emitir tal cual.

## Decisión

- `apps/desktop/src-tauri/src/events.rs` define el contrato. `TauriSessionObserver` lo emite a todas las ventanas con `AppHandle::emit`, que solo encola el evento y no bloquea el hilo de control de la sesión.
- `session:state-changed` lleva `{ "state": …, "error": … }`:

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

- `session:history-added` lleva `{ "text": "Hola, mundo.", "createdAt": 1797379200000 }`. `createdAt` son milisegundos desde el 1 de enero de 1970 (UTC), igual que en `history.json`.
- Los valores van en inglés y camelCase: son identificadores de código. Los textos en español los pone la interfaz.
- En las compilaciones de depuración, el observador también escribe cada evento en stderr, por ejemplo `dicta-me: session:state-changed {"state":"recording","error":null}`. Así se prueba M3 sin interfaz.
- `dicta-desktop` usa `serde_json` para escribir ese payload en stderr y para comprobar el JSON en las pruebas.
- La raíz de composición (`main.rs`) nunca cierra la app por un problema del dictado:
  - Si falta el modelo de voz o el del VAD, escribe en stderr `dicta-me: falta el modelo de voz {ruta}. Descárgalo como indica la sección «Modelos» del README.`.
  - Si falla otra cosa, como el atajo ocupado por otra app, escribe `dicta-me: no se pudo iniciar el dictado. {error}`.
  - En los dos casos, la ventana provisional sigue abierta sin dictado.

Se descartan:

- Solo mensajes en la consola en M3, con los eventos decididos en M4. M4 tendría que tocar la raíz de composición y el observador además de la interfaz.
- `derive` de serde en `SessionState` y `HistoryEntry`. `dicta-core` dejaría de estar libre de dependencias.
- Valores en español en los payloads. Mezclarían identificadores de código con textos de la interfaz.
- Cerrar la app si no puede dictar. Sin interfaz, la persona no sabría por qué se cerró.

## Consecuencias

- M4 solo escucha `session:state-changed` y `session:history-added`. Sus tipos de TypeScript repiten a mano este contrato, y cambiarlo pide un ADR nuevo.
- La sesión no emite su estado inicial: arranca en `Idle` sin avisar. Una ventana que se abre después no recibe los eventos anteriores. Si M4 lo necesita, agrega un comando que devuelva el estado y el historial.
- En modo dev, la consola muestra el texto dictado. Las compilaciones de release no escriben estos eventos y no abren consola en Windows.
- Los avisos de "falta el modelo" y "atajo ocupado" solo se ven en la consola. Los avisos visibles llegan con M4.
