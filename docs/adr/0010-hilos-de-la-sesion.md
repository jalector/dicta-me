# 0010. Hilos de la sesión en el núcleo y puerto `SessionObserver`

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RF-01, RF-10, RNF-08, RNF-09

## Contexto

La especificación pide transcribir en un hilo aparte para que la interfaz nunca se bloquee (`CLAUDE.md` y patrón productor-consumidor de la sección 6.3), y que la sesión ignore el atajo mientras transcribe (sección 6.2). No dice quién crea los hilos: el núcleo o la raíz de composición en `main.rs`. Tampoco dice cómo avisa el núcleo a la interfaz: la sección 6.3 pide el patrón Observer, pero la sección 6.4 no tenía un puerto de salida hacia la interfaz.

Si los hilos vivieran en `main.rs`, la regla de ignorar el atajo mientras se transcribe y el resto de la concurrencia quedarían sin probar hasta M3. Con un solo hilo, los eventos del atajo que llegan durante la transcripción se encolarían y empezarían una grabación nueva al terminar.

## Decisión

`DictationSession` vive en `dicta-core` y crea sus dos hilos con `std::thread`, unidos por canales `std::sync::mpsc`:

- **Hilo de control.** Es dueño del estado, de `AudioSource` y de `SessionObserver`. Recibe por un solo canal los eventos del atajo, los resultados del hilo de transcripción y las órdenes de la sesión. Calcula cada transición con la función pura `state::next` y es el único que avisa al observador.
- **Hilo de transcripción.** Es dueño de `Transcriber`, `TextInserter`, `HistoryRepository` y una copia del diccionario. Transcribe en español con el prompt inicial del diccionario, aplica los reemplazos, guarda en el historial y pega.

Reglas del flujo:

- `start` carga los ajustes y registra el atajo antes de crear los hilos. Si algo falla, devuelve el error sin arrancar ningún hilo.
- El callback del atajo solo envía el evento al canal del hilo de control y nunca bloquea.
- Los eventos del atajo que llegan en `Transcribing`, `Inserting` o `Paused` se descartan al recibirse. Como todo llega por un solo canal, se procesan en orden y nunca quedan en cola para después.
- El error es transitorio: la sesión avisa `Error(_)` y vuelve enseguida a `Idle`. La píldora decide cuánto tiempo mostrarlo (M4).
- Un fallo del micrófono al empezar o al terminar de grabar lleva a `Error(Microphone)`. Por eso se agregan las transiciones `Reposo → Error` y `Grabando → Error` al diagrama 6.2.
- El texto que devuelve el motor se recorta con `trim`. Si queda vacío, la sesión avisa `NoSpeech`. Si no, el diccionario, el historial y el pegado usan el texto recortado, sin los espacios que agrega Whisper.
- El texto se guarda en el historial antes de pegarlo (RNF-08). Si `append` falla, el texto se pega igual y la sesión no emite `HistoryAdded`, porque la entrada no existe.
- El `AudioBuffer` solo viaja por el canal y se libera al terminar la transcripción. Nunca se escribe en disco (RNF-03).
- Al soltar la sesión (`Drop`), el hilo de control descarta una grabación en curso y termina. El hilo de transcripción termina después de acabar lo que tenga en curso, y `Drop` espera a los dos.

Todos los puertos exigen `Send`, y `DictationSession` es `Send + Sync` para que M4 la guarde en el estado de Tauri.

El puerto nuevo `SessionObserver` recibe `SessionEvent::StateChanged` y `SessionEvent::HistoryAdded`. Su adaptador en `src-tauri` emite eventos de Tauri (M3 y M4).

Se descartan:

- Un núcleo síncrono con los hilos en `main.rs`. La concurrencia quedaría sin probar hasta M3.
- async con tokio. Agrega una dependencia grande al núcleo y complica las pruebas.
- Un solo hilo. Los eventos del atajo se encolarían durante la transcripción.
- El patrón State clásico con `Box<dyn State>`. En Rust es más código y más difícil de probar que un `enum` con una función pura.
- Un estado `Error` que dura 3 segundos en el núcleo. Bloquearía el atajo y necesitaría un temporizador.

## Consecuencias

- La regla de ignorar el atajo mientras se transcribe se prueba desde M2 con adaptadores falsos. Las pruebas esperan eventos con `recv_timeout` y el transcriptor falso usa una compuerta para fijar el orden, sin `thread::sleep`.
- `dicta-core` sigue sin dependencias: solo usa la biblioteca estándar.
- `cpal::Stream` puede no ser `Send`. El adaptador de M3 abre el stream en su propio hilo y se comunica con él por canales.
- `SessionObserver::notify` no debe bloquear: el hilo de control espera a que termine.
- `Drop` espera a que termine una transcripción en curso, así que la app puede tardar unos segundos en cerrar. Se revisa en M4 al salir desde la bandeja.
- Si el motor de voz nunca responde, la sesión se queda en `Transcribing`. No hay tiempo límite en M2; M3 mide la latencia real con whisper.cpp.
- Los ajustes se leen una vez al arrancar. Cambiarlos con la sesión en marcha, incluido volver a registrar el atajo, queda para M4.
