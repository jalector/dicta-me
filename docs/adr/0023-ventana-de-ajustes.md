# 0023. Ventana de ajustes e historial

- Estado: Aceptada
- Fecha: 2026-12-23
- Requerimientos: RF-07, RF-09, RNF-05

## Contexto

La especificación pide una ventana de ajustes e historial con pestañas, que se abre desde el menú de la bandeja (sección 5). No dice:

- Cuándo se crea la ventana, ni cómo conviven sus estilos con los de la píldora, que es transparente.
- Con qué se construye. SPEC 04 dejó abierto si necesita una librería de componentes.
- Cómo leen los datos y copian al portapapeles las pestañas. La interfaz nunca llama a librerías de sistema, y toda entrada y salida de la sesión pasa por un puerto del núcleo.

## Decisión

**Ventana** (`apps/desktop/src-tauri/src/settings_window.rs`):

- `open(app, tab)` crea la ventana `settings` al abrirla. Cerrarla la destruye, así que en reposo no gasta memoria (RNF-05). La ventana oculta de la píldora mantiene viva la app.
- `open` trabaja en el hilo `dicta-ventana`. En Windows, crear una ventana dentro de un evento del menú o de un comando síncrono congela la app.
- La ventana nace oculta y se muestra cuando la página termina de cargar, para que no se vea un destello blanco.
- Mide 720 × 560 px lógicos, con un mínimo de 600 × 440, y aparece centrada.
- La pestaña inicial va en la dirección: `index.html?tab=history`. Si la ventana ya está abierta, `open` la enfoca y emite `settings:open-tab` con `{ "tab": "history" }`.
- En `Quitting`, `open` no hace nada.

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

Se descartan:

- Definir la ventana oculta en `tauri.conf.json`, como la píldora. Sería otro proceso de WebView2 en memoria aunque nadie abra los ajustes.
- Una segunda página de Vite. Cambia la compilación, y las dos ventanas comparten casi todo.
- Fluent UI React o Radix. Son dependencias grandes, o varias, para cuatro pestañas con pocos controles.
- Agregar la entrada del evento a la lista sin volver a leer. Habría que repetir en la interfaz el límite de 20 entradas.

## Consecuencias

- Abrir la ventana tarda lo que tarda WebView2 en cargar la página, unas décimas de segundo.
- La posición y el tamaño de la ventana no se recuerdan.
- Una pestaña nueva, como Modelo en SPEC 06, solo se suma a la lista de `SettingsWindow.tsx`.
- La ventana se prueba con Vitest y `mockIPC`. Crearla, enfocarla y su aspecto se prueban a mano con `tauri dev`.
