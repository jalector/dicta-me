# 0020. Bandeja del sistema y ciclo de vida de la app

- Estado: Aceptada
- Fecha: 2026-12-20
- Requerimientos: RF-05, RF-06, RNF-08

## Contexto

RF-06 pide un icono en la bandeja con el menú pausar/activar, historial, ajustes y salir. El diagrama 6.1 de la especificación ponía el menú en React, junto a la píldora. La especificación no dice:

- Dónde vive la bandeja ni cómo muestra si la app puede dictar.
- Qué pasa con un dictado en curso al salir. RNF-08 pide que nunca se pierda.
- Qué pasa si la persona abre la app otra vez. Una segunda copia no puede registrar el atajo, que ya tiene la primera, y pone otro icono en la bandeja.

En M3, `setup` cargaba el modelo en el hilo principal, así que la app no respondía mientras cargaba. Nadie cerraba la sesión al salir: el proceso terminaba y una transcripción en curso se perdía.

Historial y Ajustes llegan con SPEC 05.

## Decisión

**Bandeja** (`apps/desktop/src-tauri/src/tray.rs`):

- Vive en Rust, con la feature `tray-icon` de Tauri, y llama directo a `DictationSession` para pausar y activar. Funciona aunque la ventana web no haya cargado.
- El menú lleva, en orden: Pausar/Activar, Historial, Ajustes, un separador y Salir. Se abre con clic izquierdo o derecho. Historial y Ajustes están desactivados hasta SPEC 05.
- `AppStatus` (`state.rs`) resume en qué punto está la app: `Starting`, `Ready`, `Busy`, `Paused`, `Unavailable(motivo)` o `Quitting`. Sale de `SessionState`: `Idle` y `Error` dan `Ready`; grabar, transcribir y pegar dan `Busy`; `Paused` da `Paused`.
- `tray_view` convierte cada `AppStatus` en el texto al pasar el ratón, la opción Pausar o Activar, qué opciones están activas y el color del icono. Pausar solo está activa en `Ready` y Activar en `Paused`. Salir solo se desactiva en `Quitting`.
- El icono sale de `default_window_icon()`. La versión gris se calcula al arrancar con `to_gray`, que usa la luminancia de cada píxel y conserva la transparencia. El icono es gris en `Starting`, `Paused` y `Unavailable`.
- La opción del menú cambia cuando la sesión avisa `Paused` o `Idle`, no al hacer clic. La sesión solo acepta la pausa en reposo, así que el menú nunca dice algo falso.

**Hilos:**

- `setup` crea la bandeja en `Starting` y lanza el hilo `dicta-arranque`, que carga el modelo y arranca la sesión.
- El hilo de arranque toma el candado de la sesión hasta terminar:
  - Si funciona, guarda la sesión y pasa a `Ready`, solo si la app sigue en `Starting`. El atajo queda registrado antes de que termine, así que un dictado puede empezar antes.
  - Si falla, pasa a `Unavailable` con el motivo y escribe el detalle en stderr.
- El hilo principal nunca espera el candado de la sesión. Pausar y Activar usan `try_lock`: si el hilo de arranque o el de salida lo tienen, el clic se ignora.
- Los cambios de la bandeja que piden otros hilos van por `run_on_main_thread`, que no bloquea. El hilo principal lee `AppStatus` al aplicarlos, así que dos avisos casi simultáneos dejan la bandeja con el último estado.
- Registrar y soltar el atajo también pasa por el hilo principal y espera su respuesta. Por eso el hilo principal no debe esperar a ningún otro hilo.

**Salida:**

- «Salir» pasa a `Quitting`, que es definitivo: ningún aviso posterior lo cambia. El menú desactiva Salir y el texto dice «dicta-me: cerrando…».
- El hilo `dicta-salida` toma el candado de la sesión, esperando al de arranque si todavía carga, la suelta y llama a `app.exit(0)`.
- Soltar la sesión descarta una grabación en curso y espera a que termine la transcripción, con su historial y su pegado (RNF-08). Es lo que ya hace `DictationSession` al soltarla.

**Instancia única** (`tauri-plugin-single-instance`):

- El plugin se registra antes que los demás. Una segunda copia lo detecta en el `setup` del plugin, le avisa a la primera y se cierra. No llega a registrar el atajo ni a crear la bandeja.
- En la primera copia, el callback del plugin emite el aviso `alreadyRunning`, y la píldora muestra «dicta-me ya está abierto» durante 4 segundos (ADR 0019). Es un aviso informativo, no un error.
- El callback corre en el hilo principal y solo emite el evento: no espera a ningún otro hilo.
- `app.exit(0)` libera el candado del plugin al salir, así que la app vuelve a abrir enseguida.

Se descartan:

- La bandeja en React. No funcionaría hasta que cargue la ventana web y necesitaría comandos para pausar.
- Cambiar la opción del menú al hacer clic. Mientras se dicta, la sesión ignora la pausa y el menú diría algo falso.
- Salir de inmediato, o esperar con un límite de 10 segundos. Las dos opciones pueden perder un dictado.
- Cargar el modelo en el hilo principal, como en M3. La bandeja no respondería durante la carga.
- Un archivo de icono gris aparte. Habría que rehacerlo con el icono propio de M6.
- Mostrar la pausa en la píldora. La píldora solo aparece mientras se dicta.
- Cerrar la segunda copia en silencio. Parecería que la app no abre, sobre todo si Windows esconde el icono en el menú de iconos ocultos.
- Una instancia única propia con un mutex con nombre. El plugin oficial ya lo hace en Windows y macOS.

## Consecuencias

- El diagrama 6.1 de la especificación pone la bandeja en `src-tauri`, con flechas directas a la sesión y desde el observador.
- Un dictado de varios minutos hace que Salir tarde. El menú desactiva Salir y el texto dice «cerrando…» mientras tanto.
- Si el arranque falla, el dictado no se reintenta sin cerrar la app.
- La bandeja no muestra la pausa ni los dictados que empiezan con el atajo hasta que la sesión los avisa.
- `tray_view`, `to_gray` y `AppStatus` son puros y se prueban con `cargo test`. El menú real y el icono se prueban a mano con `tauri dev`.
- El núcleo no cambia: una prueba de `dicta-core` comprueba que soltar la sesión termina el dictado en curso.
- `tauri dev` no arranca si hay otra copia de dicta-me abierta, porque comparten identificador: la copia abierta solo muestra el aviso. Hay que cerrarla desde la bandeja antes de desarrollar.
- `deny.toml` suma `tauri-plugin-single-instance` a los `wrappers` de `tauri`.
