# 0025. Primer arranque

- Estado: Aceptada
- Fecha: 2026-12-24
- Requerimientos: RF-07, RF-08, RNF-03, RNF-05

## Contexto

La sección 5 de la especificación describe los tres pasos del primer arranque: elegir el modelo, probar el micrófono y hacer un dictado de prueba. No dice:

- Cuándo aparece la ventana, si se puede cerrar, ni si vuelve a salir.
- Qué se hace mientras el modelo se descarga, que puede tardar varios minutos.
- Qué pasa si el atajo está ocupado cuando toca dictar.

Hasta SPEC 05, la falta del modelo se avisaba en rojo en la píldora (ADR 0019). Era la primera impresión de la app, y no decía cómo arreglarlo.

## Decisión

**Cuándo se abre** (`apps/desktop/src-tauri/src/welcome_window.rs`):

| Origen | Qué se abre |
| --- | --- |
| La app se queda sin dictado porque falta el modelo | `welcome` |
| Segunda copia de dicta-me, si falta el modelo | `welcome` |
| Segunda copia de dicta-me, en otro caso | `settings`, como en el ADR 0023 |
| Ajustes e Historial, en la bandeja | `settings`, siempre |

- «Falta el modelo» se sabe mirando el disco: el archivo no está, está incompleto o está dañado (ADR 0024). No se guarda si la persona ya vio la ventana, y `settings.json` no cambia.
- La segunda copia abre `welcome` también durante la descarga, porque la app sigue sin dictado.
- La ventana sustituye al aviso `modelMissing` de la píldora, que desaparece. `startup_notice` devuelve `null` cuando falta el modelo. Esto cambia el ADR 0019 y completa el ADR 0020.

**Ventana:**

- Es una ventana aparte, `welcome`, de 600 × 540 px lógicos. Ese también es su tamaño mínimo.
- Se crea al abrirla y se destruye al cerrarla, igual que la de ajustes (ADR 0023). Las dos comparten `window.rs`.
- Carga la misma página. `App` elige qué dibujar con la etiqueta de la ventana.
- Usa los controles, los colores y el tema de los ajustes. `Settings.css` aplica a las dos ventanas, y `Welcome.css` solo agrega la distribución de los pasos.

**Pasos** (`apps/desktop/src/components/welcome/`):

| Paso | Contenido | Para avanzar |
| --- | --- | --- |
| 1. Modelo | Los dos modelos con su tamaño | Descargar, o usar uno ya descargado |
| 2. Micrófono | Selector y medidor de volumen | Continuar, siempre activo |
| 3. Dictado de prueba | El atajo y un cuadro de texto | Terminar, siempre activo |

- El paso 1 marca el modelo que tiene una descarga a medias o, si no hay, el de los ajustes. Si los dos están a medias, decide el de los ajustes.
- La barra de la descarga se ve abajo en los tres pasos. Cancelar regresa al paso 1 de inmediato, pero no se puede empezar otra descarga hasta que termine el hilo de la anterior.
- La ventana empieza en el paso 2 si ya hay una descarga en curso: el modelo está elegido.
- Los pasos 1 y 2 le dan el foco a su título al aparecer, para seguir con el teclado desde ahí. El paso 3 se lo da al cuadro de texto.
- La ventana se puede cerrar en cualquier momento. La descarga sigue, y la píldora avisa al terminar.

**Prueba de micrófono** (`mic_test.rs`, `useMicTest.ts` y `micTest.ts`):

- `LevelMonitor`, en `dicta-adapters`, mide el nivel igual que al dictar (ADR 0018), pero descarta el audio: no lo guarda ni en memoria (RNF-03).
- El nivel sale por `microphone:level` y no por `audio:level`, para que la prueba no mueva la onda de la píldora.
- El micrófono solo está abierto en el paso 2. La interfaz espera a que abra antes de pedir que se cierre, porque Tauri no garantiza el orden de dos comandos a la vez. Si la ventana se destruye, lo cierra Rust.
- Cinco niveles seguidos de 0.35 o más, unos 250 ms, cuentan como voz. A los 5 s sin voz aparece una sugerencia. Nada de esto impide continuar.

**Dictado de prueba** (`DictationStep.tsx`):

- El texto llega por el camino real: atajo, transcripción y Ctrl+V. El cuadro recibe el foco al entrar al paso y al guardar otro atajo.
- La instrucción aparece cuando la descarga está en `idle`, el modelo de los ajustes está en disco y `startup_notice` devuelve `null`.
- Un pegado en el cuadro confirma el dictado. Escribir a mano no cuenta.
- Si el dictado no arranca por un motivo distinto del atajo, el paso muestra «Sin dictado: no se pudo iniciar», como la píldora.
- Si el atajo está ocupado, se cambia ahí mismo. Si la ventana está cerrada al terminar la descarga, se abren los ajustes en General, como al arrancar (ADR 0023).

**La píldora sobre las ventanas de dicta-me** (`pill.rs`):

- En Windows, la píldora se muestra con `ShowWindow` y `SW_SHOWNA`, y se oculta con `SW_HIDE`. `WebviewWindow::show` usa `SW_SHOW`, que activa la ventana cuando dicta-me es la app del frente, aunque lleve `WS_EX_NOACTIVATE`. Ctrl+V llegaba a la píldora, y el dictado de prueba no escribía en el cuadro. Esto completa el ADR 0019.
- `src-tauri` suma el crate `windows` solo en Windows, en la misma versión que ya usa Tauri. `Cargo.lock` no suma ningún crate.

Se descartan:

- Repetir el primer arranque hasta completar los pasos. Habría que guardar en `settings.json` cuáles se hicieron.
- Devolver el foco a la ventana después de mostrar la píldora con `set_focus`. Tauri puede simular una pulsación de Alt para lograrlo, y soltaría un atajo que se mantiene, como Ctrl+Alt+Espacio.
- Medir el nivel con `CpalAudioSource`. Acumularía en memoria el audio de toda la prueba.
- Un paso obligatorio tras otro. Un micrófono que falla dejaría a la persona atascada, y esperar la descarga sin hacer nada alarga el proceso.
- Una pestaña de los ajustes en lugar de una ventana. La persona vería opciones que todavía no necesita.
- Cancelar la descarga al cerrar la ventana, o preguntar antes de cerrar.

## Consecuencias

- La ventana toma el foco al arrancar. Solo pasa cuando no se puede dictar y la persona acaba de abrir la app.
- Si alguien borra los modelos, el primer arranque vuelve a aparecer.
- No se puede volver a abrir desde los ajustes con el modelo ya descargado.
- Si la descarga falla en los pasos 2 o 3, la barra solo ofrece Reintentar. Para elegir el otro modelo hay que cerrar la ventana y volver a abrirla.
- Si Windows bloquea el micrófono y la persona da el permiso, la prueba no se repite sola: hay que elegir otro micrófono o volver a entrar al paso.
- El límite de voz es una constante. Si no sirve para un micrófono, se ajusta en `micTest.ts`.
- La ventana se prueba con Vitest y `mockIPC`. Crearla, enfocarla y su aspecto se prueban a mano con `tauri dev`.
