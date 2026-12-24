# 0023. Ventana de ajustes e historial

- Estado: Aceptada
- Fecha: 2026-12-23
- Requerimientos: RF-07, RF-09, RF-10, RF-11, RNF-05

## Contexto

La especificación pide una ventana de ajustes e historial con pestañas, que se abre desde el menú de la bandeja (sección 5). No dice:

- Qué más la abre. Con el atajo ocupado, la app arranca sin dictado (ADR 0020), y hacía falta editar `settings.json` y reiniciarla.
- Cuándo se crea la ventana, ni cómo conviven sus estilos con los de la píldora, que es transparente.
- Con qué se construye. SPEC 04 dejó abierto si necesita una librería de componentes.
- Cómo se elige un atajo, cuáles se aceptan y qué pasa si otra app ya lo usa.
- Qué se ve si el micrófono elegido no está conectado.
- Cómo se escribe un salto de línea en el diccionario, y qué reemplazos se aceptan.
- Cómo leen los datos y copian al portapapeles las pestañas. La interfaz nunca llama a librerías de sistema, y toda entrada y salida de la sesión pasa por un puerto del núcleo.

## Decisión

**Ventana** (`apps/desktop/src-tauri/src/settings_window.rs`):

- `open(app, tab)` crea la ventana `settings` al abrirla. Cerrarla la destruye, así que en reposo no gasta memoria (RNF-05). La ventana oculta de la píldora mantiene viva la app.
- `open` trabaja en el hilo `dicta-ventana`. En Windows, crear una ventana dentro de un evento del menú o de un comando síncrono congela la app.
- La ventana nace oculta y se muestra cuando la página termina de cargar, para que no se vea un destello blanco.
- Mide 720 × 560 px lógicos, con un mínimo de 600 × 440, y aparece centrada.
- La pestaña inicial va en la dirección: `index.html?tab=history`. Si la ventana ya está abierta, `open` la enfoca y emite `settings:open-tab` con `{ "tab": "history" }`.
- En `Quitting`, `open` no hace nada.

**Qué la abre:**

| Origen | Pestaña |
| --- | --- |
| Ajustes, en la bandeja | General |
| Historial, en la bandeja | Historial |
| Arranque con el atajo ocupado | General |
| Segunda copia de dicta-me | La que esté abierta, o General |

- Con el atajo ocupado, la píldora avisa y General dice «Otra app usa este atajo. Elige otro para poder dictar». Al elegir uno libre, el dictado arranca sin reiniciar la app.
- General pide el motivo con `startup_notice`, el mismo comando que usa la píldora. Lo vuelve a pedir después de cada cambio y con cada `app:notice`. Los demás motivos, como la falta del modelo, siguen solo en la píldora y en la bandeja: en esta ventana no se pueden arreglar todavía.
- La segunda copia sigue mostrando «dicta-me ya está abierto» en la píldora. Abrir también la ventana completa el ADR 0020: quien abre la app dos veces suele estar buscando dónde configurarla.

**Una sola página para las dos ventanas:**

- `main.tsx` lee la etiqueta de la ventana, la pone en `data-window` del elemento raíz y se la pasa a `App`, que dibuja la píldora o los ajustes.
- Las dos ventanas cargan las dos hojas de estilo. Por eso los estilos globales de `Pill.css` y de `Settings.css` llevan `:root[data-window="…"]`.

**Interfaz:**

- CSS propio y controles nativos de HTML, con los colores de la píldora y el tema claro u oscuro del sistema.
- Las pestañas siguen el patrón `tablist`: las flechas, Inicio y Fin cambian de pestaña.

**Comandos:**

- La interfaz lee el historial con `recent_history` y copia con `copy_text`. Los dos usan los adaptadores de `dicta-adapters` y corren fuera del hilo principal.
- No hay puertos nuevos en el núcleo. Los puertos de la sección 6.4 son lo que necesita la sesión para dictar, y la sesión no copia textos del historial.
- El historial se vuelve a leer con cada `session:history-added`, que sale después de guardar la entrada. Así la lista siempre es la del archivo.
- Los comandos no devuelven el detalle de un error: sale en stderr. Los textos en español los pone la interfaz, como en la píldora (ADR 0019). Si el historial no se puede leer, la pestaña dice «No se pudo leer el historial».
- Hay un comando por ajuste (`set_hotkey`, `set_mode`…). Cada uno cambia un solo campo de los ajustes del disco, los guarda y reinicia la sesión (ADR 0022). Devuelven los ajustes ya aplicados, o el nombre de un error: `hotkeyInvalid`, `hotkeyTaken`, `storage` o `startFailed`.
- Si los ajustes no se pueden leer, la ventana dice «No se pudieron leer los ajustes».

**Elegir el atajo:**

- La persona pulsa «Cambiar» y después la combinación. El atajo se envía al soltar la tecla principal: si se enviara al pulsarla, el atajo nuevo empezaría a grabar mientras sigue presionado.
- Esc sola, el botón «Cancelar» o perder el foco cancelan la captura.
- Se acepta `Ctrl`, `Alt` o `Win` con otra tecla, o una tecla F1 a F24. Una letra sola, o con `Shift`, no se podría volver a escribir en ninguna app. La regla no aplica al atajo que ya está en `settings.json`.
- La captura ignora las teclas de símbolo, como `Ñ`, `,` o `-`. `global-hotkey` las registra en Windows según su posición en el teclado de Estados Unidos, así que en un teclado en español el atajo quedaría en otra tecla.
- Antes de guardar, `is_available` registra el atajo y lo suelta. Si otra app lo usa, el anterior sigue funcionando y no hay nada que deshacer.
- El atajo actual sigue activo durante la captura. Pulsarlo empieza un dictado normal.

**Elegir el micrófono:**

- `list_microphones` devuelve los nombres de `input_device_names`, de `dicta-adapters`, sin abrir ningún micrófono. Tampoco pasa por un puerto nuevo.
- La lista se lee al abrir la pestaña y cada vez que la ventana recupera el foco. Si no se puede leer, la pestaña dice «No se pudo leer la lista de micrófonos».
- Un micrófono elegido que no está en la lista se conserva como «(no conectado)». Mientras tanto se dicta con el predeterminado del sistema, y al reconectarlo se vuelve a usar (ADR 0013).
- Dos micrófonos con el mismo nombre se ven como uno solo. El adaptador usa el primero.

**Editar el diccionario:**

- Un campo de una línea no puede guardar `\n`. En el formulario y en la lista el salto se ve como `⏎`, y se convierte en `\n` al guardar. El botón «Salto de línea» lo inserta donde está el cursor.
- No se guarda una frase vacía, un reemplazo vacío ni una frase repetida. Dos frases son la misma aunque cambien las mayúsculas, porque el núcleo las busca así (ADR 0009). Un reemplazo vacío borraría palabras del dictado sin que se note.
- Las reglas viven en `dictionaryForm.ts`. El comando `set_dictionary` guarda la lista completa tal como llega.
- Las entradas nuevas van al final. Editar conserva la posición, y mientras se edita una no se pueden cambiar las demás.
- Borrar no pide confirmación.
- Si no se puede guardar, el formulario conserva lo escrito y el error se ve junto a la entrada.

Se descartan:

- Definir la ventana oculta en `tauri.conf.json`, como la píldora. Sería otro proceso de WebView2 en memoria aunque nadie abra los ajustes.
- Una segunda página de Vite. Cambia la compilación, y las dos ventanas comparten casi todo.
- Fluent UI React o Radix. Son dependencias grandes, o varias, para cuatro pestañas con pocos controles.
- Probar otros atajos hasta encontrar uno libre al arrancar. La persona no sabría cuál usar.
- Agregar la entrada del evento a la lista sin volver a leer. Habría que repetir en la interfaz el límite de 20 entradas.
- Casillas para los modificadores y una lista de teclas. Son más lentas de usar.
- Leer la lista de micrófonos cada pocos segundos, o escuchar los cambios de Windows. Es más trabajo para algo que ocurre pocas veces.
- Un campo de varias líneas para el reemplazo. Un salto al final no se distingue, y Entrar no podría guardar.
- Suspender el atajo actual durante la captura. Pediría otro estado más en la sesión.

## Consecuencias

- Si el atajo está ocupado al arrancar, la ventana toma el foco. Solo pasa cuando no se puede dictar y la persona acaba de abrir la app.
- Windows y WebView2 se quedan con algunas combinaciones, como Win+L, y la captura no las recibe.
- En un teclado en español, `Ctrl+Alt` equivale a AltGr: un atajo como `Ctrl+Alt+Q` impide escribir `@`.
- Abrir la ventana tarda lo que tarda WebView2 en cargar la página, unas décimas de segundo.
- La posición y el tamaño de la ventana no se recuerdan.
- Una pestaña nueva, como Modelo en SPEC 06, solo se suma a la lista de `SettingsWindow.tsx`.
- La ventana se prueba con Vitest y `mockIPC`. Crearla, enfocarla y su aspecto se prueban a mano con `tauri dev`.
