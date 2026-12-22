# 0019. Píldora flotante

- Estado: Aceptada
- Fecha: 2026-12-20
- Requerimientos: RF-05, RNF-05, RNF-08

## Contexto

RF-05 pide una píldora flotante que muestre escuchando, transcribiendo, listo o error. La sección 5 de la especificación dice que aparece abajo al centro y que "Listo" dura un segundo. No dice:

- Cómo se muestra encima de la app donde se va a pegar sin quitarle el foco. Si la píldora toma el foco, el texto se pega en otro lado.
- En qué monitor aparece.
- Cuánto dura un error, ni qué pasa si empieza otro dictado mientras se ve.
- Quién decide cuándo se muestra la ventana: Rust, que recibe los eventos, o React, que dibuja.
- Cómo se entera la persona de que el dictado no pudo arrancar. La app no tiene ventana principal, y sin aviso el atajo simplemente no responde.

## Decisión

**Ventana** (`tauri.conf.json` y `apps/desktop/src-tauri/src/pill.rs`):

- Una sola ventana, `pill`, definida en `tauri.conf.json` como la provisional. Tauri la crea oculta antes de `setup`.

  | Propiedad | Valor |
  | --- | --- |
  | `width` × `height` | 420 × 64 px lógicos |
  | `transparent`, `alwaysOnTop`, `skipTaskbar` | `true` |
  | `decorations`, `shadow`, `resizable`, `visible`, `focus`, `focusable` | `false` |

- `focusable: false` pone `WS_EX_NOACTIVATE` en Windows: mostrar la ventana no le quita el foco a la app de destino.
- `setup` llama a `set_ignore_cursor_events(true)`, que `tauri.conf.json` no ofrece. Los clics pasan a la ventana de abajo.
- La píldora va siempre en el monitor principal, abajo al centro de su área de trabajo, 24 px lógicos por encima de la barra de tareas (`pill_position`). La posición se recalcula cada vez que se muestra, por si cambió el monitor o la escala.

**Quién muestra la ventana:**

- Solo el ViewModel de React (`usePill`), con el comando `set_pill_visible`. Llama al comando cuando cambia la visibilidad, en un efecto que corre después de actualizar el DOM: la ventana se muestra con la píldora ya dibujada.
- Oculta, la píldora no dibuja nada y no deja animaciones corriendo (RNF-05).

**Estados** (`apps/desktop/src/viewmodels/pillState.ts`):

| Entrada | Píldora |
| --- | --- |
| `recording` | "Escuchando" con la onda vacía. Reemplaza cualquier mensaje y cancela su temporizador. |
| `audio:level` | Suma el nivel a la onda, que guarda los últimos 24. Fuera de "Escuchando" se ignora. |
| `transcribing`, `inserting` | "Transcribiendo" |
| `idle` después de `inserting` | "Listo" durante 1 s |
| `error` | El mensaje en rojo durante 4 s |
| `idle` después de otro estado, `paused` | Sin cambios: un error sigue hasta que vence |
| Aviso de la app | El aviso durante 4 s. Se ignora en "Escuchando" y "Transcribiendo". |
| Vence el temporizador | Oculta |

- Los mensajes de error son "No se pudo usar el micrófono", "No se reconoció ninguna voz", "No se pudo transcribir el audio" y "No se pudo pegar. El texto está en el historial".
**Avisos** (`apps/desktop/src-tauri/src/notices.rs`):

- Si el dictado no puede arrancar, el hilo de arranque emite `app:notice` con `{ "notice": "modelMissing" }`, `"hotkeyUnavailable"` o `"startFailed"`, según `StartFailure`.
- La ventana de la píldora puede cargar después de que salga el evento. Por eso la píldora también pide el comando `startup_notice` al cargar: devuelve el aviso del arranque fallido, o `null`. Si el aviso llega por los dos caminos, solo se reinicia su temporizador.
- Los avisos de arranque se ven en rojo, como los errores: "Sin dictado: falta el modelo de voz", "Sin dictado: el atajo no está disponible" y "Sin dictado: no se pudo iniciar". El detalle, como la ruta del modelo, sigue saliendo en stderr.
- Un aviso no interrumpe un dictado en curso: se ignora en "Escuchando" y "Transcribiendo".
- Si se abre una segunda copia, la primera emite `alreadyRunning` y la píldora muestra "dicta-me ya está abierto" con el estilo normal: no es un error (ADR 0020).

- La píldora sigue el tema claro u oscuro del sistema con `prefers-color-scheme`. Los errores son rojos con texto blanco en los dos temas.
- El texto va en un elemento con `role="status"`.
- CSS propio en `Pill.css`, sin librerías.

Se descartan:

- El monitor del ratón o el de la app activa. El de la app activa necesita la API de Win32, y la persona eligió el monitor principal porque es lo más predecible.
- Dejar el error hasta el siguiente dictado. La píldora deja pasar los clics, así que no se podría cerrar.
- Una píldora siempre oscura. La persona eligió seguir el tema del sistema.
- Mostrar la ventana desde Rust y ocultarla desde React. Dos dueños de la visibilidad pueden contradecirse, y los tiempos solo se prueban bien en un lugar.
- Un texto aparte para `inserting`. Dura unos 250 ms y solo parpadearía.
- Remitir a Ctrl+V cuando falla el pegado. Si lo que falló fue escribir en el portapapeles, Ctrl+V pegaría otra cosa; el historial siempre tiene el texto (RNF-08).
- Crear la ventana desde Rust. Tauri ya la crea desde la configuración; solo los clics necesitan código.
- Un cuadro de diálogo del sistema para el arranque fallido. Toma el foco y necesita un plugin más; la píldora ya muestra mensajes.
- Mandar el texto del aviso desde Rust. Los textos de la píldora viven en un solo lugar, la interfaz, y Rust manda solo el nombre del aviso.

## Consecuencias

- La app ya no tiene ventana visible al arrancar: la ventana provisional, su ViewModel y el comando `core_version` se borran.
- Si `focusable: false` no basta y la app de destino pierde el foco al mostrar la píldora, la mitigación es dejar la ventana siempre visible y transparente, y que React solo dibuje mientras se dicta. Se prueba a mano en Bloc de notas y Chrome.
- WebView2 puede pausar los dibujos de una ventana oculta. Como la píldora oculta no dibuja nada, al mostrarse no queda contenido viejo; el ViewModel no usa `requestAnimationFrame`.
- Una persona que trabaja en un monitor secundario no ve la píldora. Cambiar de monitor solo toca `pill.rs`.
- En macOS, `transparent` sin la API privada de macOS no tiene efecto. La píldora en macOS queda para la siguiente fase.
- El aviso de arranque dura 4 segundos y puede pasar inadvertido. El icono gris de la bandeja y su texto conservan el motivo (ADR 0020).
- La lógica de estados es una función pura y el ViewModel se prueba con Vitest, `mockIPC` y temporizadores falsos. La posición se prueba con `cargo test`.
