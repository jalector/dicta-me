# 0026. Pruebas de extremo a extremo

- Estado: Aceptada
- Fecha: 2026-12-26
- Requerimientos: RF-01, RF-04, RF-05, RF-09, RF-10

## Contexto

La especificación pide pruebas de extremo a extremo con WebdriverIO y `tauri-driver` (sección 7). La app siempre usa el micrófono real, así que una prueba automática no puede «hablarle». La especificación tampoco dice:

- Cómo se separan las pruebas de los datos y de la app de la persona.
- Cómo se activa un atajo global: WebDriver solo escribe dentro de la página.
- Dónde se pega el texto, ni dónde corren las pruebas.

## Decisión

**Copia de prueba.** Es la misma app, compilada en release con `pnpm --dir apps/desktop e2e:build` y dos diferencias:

- La feature de Cargo `e2e` cambia el micrófono por `WavAudioSource`, que devuelve `{data_dir}/e2e.wav` (`apps/desktop/src-tauri/src/e2e.rs`). El atajo, Whisper, el historial y el pegado son los reales. La feature no está en `default`, y ningún comando de distribución la activa.
- `tauri.e2e.conf.json` le da el identificador `io.github.jalector.dictame.e2e`. Con él tiene su propia carpeta de datos y su propia instancia única, y se abre junto al dicta-me de la persona.

**Pruebas** (`apps/desktop/e2e/`). `pnpm --dir apps/desktop e2e` corre cada archivo `*.e2e.ts` en una sesión nueva de la app:

1. `wdio.conf.ts` comprueba que `target/release/dicta-desktop.exe` es la copia de prueba. La app normal se compila en la misma ruta, y las pruebas usarían los datos de la persona.
2. `driver.ps1` lee del registro la versión de WebView2 y baja el `msedgedriver` de esa versión a `e2e/.cache/`, si no está. Comprueba que tenga una firma válida de Microsoft.
3. Antes de abrir la app se escriben sus ajustes y su audio, se borra su historial y se copian los modelos que falten desde la carpeta de datos real.
4. Un `MutationObserver` guarda los textos que muestra la píldora. «Transcribiendo» y «Listo» duran poco, y consultarlos cada cierto tiempo podría perderlos.
5. Una segunda copia abre los ajustes (ADR 0023). WebDriver no puede usar la bandeja.
6. La prueba pide `set_mode` con el modo que ya está guardado. No cambia nada, pero espera a que termine el arranque. Así no hace falta una espera fija.
7. El cursor queda en «Reemplazar por», de la pestaña Diccionario. El texto se pega ahí y no se guarda.
8. `keys.ps1` pulsa `Ctrl+Alt+F11` con teclas reales. Antes comprueba con `GetForegroundWindow` que la ventana del frente es de la copia de prueba. Si es otra, falla sin pulsar nada. `document.hasFocus()` no sirve: con el driver devuelve `true` en todas las ventanas.

Al terminar, también si algo falla, se sueltan las teclas, se restaura el texto del portapapeles y se cierran la app, `tauri-driver` y `msedgedriver`.

**Protocolo.** WebdriverIO 10 usa su configuración por defecto. No hizo falta forzar WebDriver clásico.

**Dependencias.** `tauri-driver` 2.2.0 se instala con `cargo install`, como `cargo-deny`. WebdriverIO trae `edgedriver`, `geckodriver` y `esbuild`, que piden correr scripts al instalarse. `pnpm-workspace.yaml` los rechaza: las pruebas usan su propio driver, y esbuild funciona sin el suyo.

**Dónde corren.** Solo en la PC de la persona, con Windows. La CI revisa con clippy que la feature `e2e` compila, y con ESLint y `tsc` el código de las pruebas.

Se descartan:

- Un micrófono virtual. Instala un controlador en el equipo.
- `@wdio/tauri-service`. Su modo por defecto mete un servidor WebDriver dentro de la app.
- Pegar en Bloc de notas u otra app. Hay que controlar una ventana ajena, y el texto podría llegar a un documento de la persona.
- Correr las pruebas en la CI. Dependen del foco y del teclado de un escritorio real.
- Probar así los ajustes, el primer arranque y los fallos. Los cubren Vitest, `cargo test` y las listas manuales de SPEC 05 y SPEC 06.

## Consecuencias

- Durante la prueba, unos 10 segundos por archivo, no se puede usar el equipo: la ventana de prueba necesita el foco.
- Si el portapapeles tenía una imagen o archivos, se pierden. Solo se restaura el texto, igual que en la app (ADR 0014).
- `e2e:build` y `tauri build` escriben en la misma ruta, y cada uno reemplaza al otro.
- Cuando WebView2 se actualiza, la siguiente corrida baja otro driver y necesita internet.
- Nadie corre estas pruebas de forma automática. La plantilla de pull request las pide.
- Una dependencia nueva con script de instalación hace fallar `pnpm install` hasta que se decida en `pnpm-workspace.yaml`.
