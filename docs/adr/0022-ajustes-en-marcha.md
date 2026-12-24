# 0022. Aplicar los ajustes con la app abierta

- Estado: Aceptada
- Fecha: 2026-12-23
- Requerimientos: RF-07, RF-10, RF-11, RNF-05, RNF-08

## Contexto

La sesión lee los ajustes una sola vez, al arrancar, y registra el atajo en ese momento (ADR 0010). La ventana de ajustes de SPEC 05 aplica cada cambio al instante, así que hace falta una forma de cambiar el atajo, el modo, el micrófono y el diccionario sin cerrar la app.

SPEC 04 decidió hacerlo reiniciando la sesión y reutilizando el modelo cargado. Quedaban dos problemas:

- La sesión es dueña de su `Transcriber`. Al soltarla, el modelo sale de la memoria y hay que volver a cargarlo.
- Soltar la sesión mientras graba descarta el audio sin avisar a nadie. Al salir de la app no importa, pero en un reinicio se perdería un dictado y la píldora se quedaría en «Escuchando».

## Decisión

**Comandos** (`apps/desktop/src-tauri/src/settings.rs`):

- Cada ajuste tiene su comando. Lee los ajustes del disco, cambia un solo campo, los guarda y reinicia la sesión. Si no cambia nada, no reinicia.
- Todo ocurre con el candado de `Runtime` tomado, así que dos cambios seguidos se aplican de uno en uno y no se pisan.
- Si no se puede guardar, el comando termina sin tocar la sesión.
- Los comandos corren con `spawn_blocking`, porque pueden esperar a que termine un dictado. Si un cambio tarda más de 500 ms, la ventana lo explica.

**Modelo compartido:**

- `SharedTranscriber` (`crates/dicta-adapters/src/whisper.rs`) envuelve `WhisperTranscriber` en un `Arc`. Cada sesión recibe un clon.
- `AppState` guarda un `Runtime` con la sesión y el modelo cargado (`LoadedModel`), detrás de un solo candado.
- `start_dictation` reutiliza el modelo si es el de los ajustes. Si no, suelta el anterior antes de cargar el nuevo, para no tener dos en memoria (RNF-05).
- El modelo se conserva aunque el atajo esté ocupado. Al elegir otro atajo no se vuelve a cargar.

**Reinicio** (`apps/desktop/src-tauri/src/restart.rs`):

| `AppStatus` | Paso |
| --- | --- |
| `Ready` | Pausa la sesión y espera a que lo confirme |
| `Starting`, `Busy` | Espera a que termine el dictado, con su historial y su pegado (RNF-08) |
| `Paused`, `Unavailable` | Reinicia |
| `Quitting` | No hace nada: la app se cierra |

- La sesión solo se suelta en pausa o sin dictado. En pausa ignora el atajo, así que no puede empezar un dictado a la mitad del reinicio.
- La sesión ignora la pausa si un dictado empezó justo antes. Por eso la pausa se vuelve a pedir cada vez que la app queda en `Ready`.
- `AppState::wait_change` espera cada cambio con una `Condvar` y un contador. Comparar el contador, y no el estado, ve también un cambio que va y vuelve, como `Ready` → `Busy` → `Ready`.
- Al reiniciar, la app pasa a `Starting` y sigue el mismo camino que el arranque: `Ready` si funciona, o `Unavailable` con el motivo si falla.
- Si la persona tenía la app en pausa, la sesión nueva queda en pausa.
- Si el arranque falla, la píldora avisa y el comando devuelve `startFailed` solo cuando el motivo es distinto del que ya había. Sin esa regla, cambiar el diccionario con el atajo ocupado repetiría cada vez un aviso ya visto.
- El reinicio nunca corre en el hilo principal, porque puede esperar varios segundos. El hilo principal sigue sin esperar el candado: mientras tanto, Pausar y Activar no hacen nada, y «Salir» espera en su propio hilo (ADR 0020).

Se descartan:

- Un método `update_settings` en el núcleo. Cada hilo de la sesión tendría que cambiar sus adaptadores en marcha, y el atajo se tendría que registrar otra vez desde dentro. SPEC 04 ya lo descartó.
- Pedir a la persona que reinicie la app.
- Soltar la sesión en cuanto quede en reposo, sin pausarla. Un dictado puede empezar entre la comprobación y el cierre.
- Volver a cargar el modelo en cada cambio. Con el modelo preciso tarda más, y agregar tres palabras al diccionario lo cargaría tres veces.
- `impl Transcriber for Arc<T>` en el núcleo. El núcleo no necesita saber que el modelo se comparte.

## Consecuencias

- En reposo, un cambio se aplica casi al instante. Durante un dictado espera a que termine, hasta los 5 minutos del límite de grabación (ADR 0011).
- El icono de la bandeja se ve gris un instante al aplicar un cambio, porque la app pasa por `Paused` y `Starting`.
- `dicta-core` no cambia: el reinicio usa la pausa que la bandeja ya usaba.
- El modelo sigue en memoria aunque la app se quede sin dictado por el atajo.
- `restart_step` y la espera se prueban sin una sesión real. El reinicio completo se prueba a mano con `tauri dev`.
- SPEC 06 puede cambiar de modelo con el mismo reinicio.
