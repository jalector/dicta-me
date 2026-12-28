# SPEC 07 — M5 · Pruebas de extremo a extremo

> **Estado:** Implementado
> **Depende de:** SPEC 03, SPEC 04, SPEC 05, SPEC 06
> **Fecha:** 2026-12-24
> **Requerimientos:** RF-01, RF-03, RF-04, RF-05, RF-09, RF-10, RNF-02, RNF-04, RNF-05
> **Objetivo:** Comprobar que dicta-me cumple los criterios del MVP con un dictado automático de extremo a extremo, mediciones de precisión y recursos, y una lista manual corta.

## 1. Por qué existe este spec

M4 dejó RF-05 a RF-11 listos para probar a mano. Falta comprobar el dictado completo sin una persona delante, y dos metas que nunca se han medido: la precisión (RNF-02) y los recursos (RNF-05).

Hay varios puntos abiertos que este spec cierra:

- La app siempre usa el micrófono real, así que una prueba automática no puede «hablarle» (ADR 0026).
- RNF-02 pide 15 % de error o menos, pero no dice con qué audio ni qué cuenta como error (ADR 0027).
- RNF-05 no dice cómo se miden la memoria y la CPU (ADR 0027).
- M5 termina con los criterios del MVP, pero uno pide instalar la app, y el instalador llega en M6 (ADR 0028).

**Mediciones previas.** Se hicieron el 2026-12-24 en la PC de desarrollo, con código desechable:

| Qué se midió | Resultado |
| --- | --- |
| Error del modelo preciso en CHM150, contando todo | 18.7 % (20 audios, 769 palabras) |
| Lo mismo, sin muletillas | 16.5 % |
| Error en CIEMPIESS Test, contando todo y sin muletillas | 19.1 % y 16.6 % (14 audios, 802 palabras) |
| App en reposo con el modelo preciso, compilación debug | 1 082 MB de memoria privada y 0.20 % de CPU de 4 núcleos |
| `tauri-driver` 2.2.0 con `msedgedriver` 159.0.4402.78 | Abre la app y controla las ventanas `pill` y `settings` |

La precisión es el riesgo principal: las muestras son pequeñas, pero ninguna llega a la meta. Por eso va primero en el plan.

## 2. Alcance

**Entra:**

- Comando `dicta-cli wer`, que mide el error de palabras del modelo preciso con el corpus CHM150.
- Si el error pasa de 15 %, un paso acotado para ajustar whisper.cpp y volver a medir.
- Feature de Cargo `e2e`, apagada por defecto, que cambia el micrófono por un WAV.
- Pruebas con WebdriverIO y `tauri-driver` del dictado completo, en modo mantener y en modo alternar.
- Script que mide la memoria y la CPU de la app, y falla si pasa de RNF-05.
- Lista manual en `docs/pruebas-manuales.md`: dictado en Bloc de notas, y uso sin Wi-Fi.
- Documentación: secciones 2, 4, 6.1, 7 y 9 de la especificación, `CLAUDE.md`, `README.md` y la plantilla de pull request.
- Tres ADR en `docs/adr/`, del `0026` al `0028`.

**Fuera de alcance (para specs futuros):**

- Pruebas en Word, Chrome y Slack. La persona las sacó del criterio del MVP.
- La prueba de instalar y dictar en menos de 3 minutos. Pasa a M6, que ya la tiene como criterio de terminado.
- Pruebas automáticas de los ajustes, el primer arranque y los fallos. Siguen cubiertas con Vitest, `cargo test` y las listas de SPEC 05 y SPEC 06.
- Correr las pruebas de extremo a extremo en la CI, o en macOS.
- Cambiar a un modelo de voz más grande.
- Medir la precisión del modelo rápido como criterio.
- Instalador, icono propio y firma: M6.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. `dicta-core` no cambia. El formato de `settings.json` y `history.json` tampoco.

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `crates/dicta-cli/src/wer.rs` | Normalización y cálculo del error, como funciones puras |
| `crates/dicta-cli/src/corpus.rs` | Lectura del corpus y armado de los audios |
| `crates/dicta-cli/src/main.rs` y `lib.rs` | Comando `wer` y los módulos nuevos |
| `crates/dicta-cli/tests/wer.rs` | Pruebas nuevas |
| `crates/dicta-cli/Cargo.toml` | `parquet` y `claxon` |
| `crates/dicta-adapters/src/whisper.rs` | Solo si hace falta el paso 2 |
| `apps/desktop/src-tauri/Cargo.toml` | Feature `e2e`, con `hound` opcional |
| `apps/desktop/src-tauri/src/e2e.rs` | `WavAudioSource` |
| `apps/desktop/src-tauri/src/main.rs` | `audio_source`, que elige el micrófono o el WAV |
| `apps/desktop/src-tauri/tauri.e2e.conf.json` | Identificador de la copia de prueba |
| `apps/desktop/e2e/wdio.conf.ts` y `tsconfig.json` | Configuración de WebdriverIO y de TypeScript |
| `apps/desktop/e2e/app.ts` | Preparar la carpeta de datos, abrir los ajustes y registrar la píldora |
| `apps/desktop/e2e/dictation-hold.e2e.ts` y `dictation-toggle.e2e.ts` | Las pruebas |
| `apps/desktop/e2e/keys.ps1` | Teclas reales, con comprobación de la ventana del frente |
| `apps/desktop/e2e/driver.ps1` | Descarga `msedgedriver` |
| `apps/desktop/e2e/resources.ps1` | Medición de memoria y CPU |
| `apps/desktop/package.json` y `eslint.config.js` | Comandos, dependencias y lint de `e2e/` |
| `.gitignore` | `apps/desktop/e2e/.cache/` |
| `.github/workflows/ci.yml` | Clippy con la feature `e2e` |
| `.github/pull_request_template.md` | Casilla de las pruebas de extremo a extremo |
| `docs/pruebas-manuales.md` | Lista manual y sus resultados |

**Dependencias nuevas:**

| Paquete | Dónde | Uso |
| --- | --- | --- |
| `parquet` 60, sin las features por defecto y con `snap` | `dicta-cli` | Leer el corpus |
| `claxon` 0.4 | `dicta-cli` | Decodificar los audios FLAC del corpus |
| `hound` 3.5, opcional | `dicta-desktop` | Leer el WAV de prueba |
| `@wdio/cli`, `@wdio/globals`, `@wdio/local-runner`, `@wdio/mocha-framework` y `@wdio/spec-reporter` 10 | `devDependencies` de `apps/desktop` | WebdriverIO |

`tauri-driver` 2.2.0 se instala con `cargo install`, como `cargo-deny`. La 3.0 todavía es alpha.

### 3.1 Precisión

**Corpus.** CHM150, de la UNAM: habla espontánea del centro de México, grabada con micrófono.

| Dato | Valor |
| --- | --- |
| Contenido | 2 663 fragmentos de 150 personas, 1.64 horas y 13 161 palabras |
| URL | `https://huggingface.co/datasets/carlosdanielhernandezmena/chm150_asr/resolve/67d0db9951c388407ea75dda64e83bd533409e26/chm150_asr/train-00000-of-00001.parquet` |
| Bytes | 110 058 240 |
| SHA-256 | `f4a516b4bb69050897457428907f5df1c04ad89901aa83340ad68b68c05e7fe5` |
| Licencia | CC BY-SA 4.0 |

- El archivo se baja a mano con el comando del README. No entra al repositorio.
- `dicta-cli wer` comprueba el SHA-256 antes de medir.

**Audios.** Los fragmentos duran unos 2 segundos, mucho menos que un dictado. Se ordenan por `audio_id` y se unen los seguidos de una misma persona, con 0.4 s de silencio entre ellos, hasta 24 s. Salen unos 370 audios.

**Error de palabras** (`wer.rs`):

```rust
pub const WER_GATE: f64 = 0.17;

pub enum WerRule { Strict, Dictation }
pub struct WerCount { pub errors: usize, pub words: usize } // palabras de la referencia

pub fn words(text: &str, rule: WerRule) -> Vec<String>;
pub fn count_errors(reference: &str, result: &str, rule: WerRule) -> WerCount;
```

- Los errores son las palabras cambiadas, faltantes o sobrantes. El total suma los errores de todos los audios y los divide entre todas las palabras.
- `Strict` solo quita mayúsculas y signos.
- `Dictation` es la que decide RNF-02. Se aplica igual a la referencia y al resultado, en este orden:

| Paso | Ejemplo |
| --- | --- |
| Quitar mayúsculas y signos. Los acentos cuentan. | `¿Qué sería?` → `qué sería` |
| Pasar a palabras los enteros de 0 a 999 999 | `3` → `tres`, `1,000` → `mil` |
| Quitar las muletillas | `um las nubes este` → `las nubes` |
| Juntar palabras seguidas repetidas | `son son son` → `son` |

- Muletillas: `e`, `eh`, `em`, `eem`, `ehm`, `um`, `uhm`, `hm`, `m`, `mm`, `mmm`, `om`, `am`, `ah` y `este`.

**Comando:**

```bash
cargo run --release -p dicta-cli -- wer --corpus <archivo.parquet> [--limit 40]
```

- Usa el modelo preciso de la carpeta de datos. `--model`, `--vad-model` y `--threads` funcionan como en `bench`.
- Imprime el error con las dos reglas, el número de palabras y los cinco audios con más error.
- Con el corpus completo, termina con código 1 si el error `Dictation` pasa de 17.0 %. Tarda unos 18 minutos en la PC de desarrollo.
- `--limit` toma audios repartidos por todo el corpus, para una prueba rápida. No aplica la puerta.

**Ajustes permitidos en el paso 2,** solo para el modelo preciso:

1. Beam search con `beam_size` 5, en lugar de greedy.
2. Margen de 200 ms alrededor de la voz en el VAD.
3. Los dos juntos.

### 3.2 App de prueba

**Feature `e2e`** (`e2e.rs`):

```rust
/// Devuelve en `stop` el audio de `{data_dir}/e2e.wav`, como si se hubiera grabado.
pub struct WavAudioSource { path: PathBuf }
impl AudioSource for WavAudioSource { /* … */ }
```

- `audio_source` en `main.rs` devuelve `CpalAudioSource` o, con la feature, `WavAudioSource`. Es lo único que cambia: el atajo, Whisper, el historial y el pegado son los reales.
- La feature no está en `default`, y ningún comando de distribución la activa.

**Identidad propia** (`tauri.e2e.conf.json`):

```json
{ "identifier": "io.github.jalector.dictame.e2e" }
```

- La copia de prueba usa `%APPDATA%\io.github.jalector.dictame.e2e`. No toca los ajustes ni el historial de la persona, y puede abrirse junto a su dicta-me.
- Su atajo es `Ctrl+Alt+F11`.
- Antes de cada prueba se escriben `settings.json` y `e2e.wav`, se borra `history.json` y se copian los modelos que falten desde la carpeta de datos real.
- El audio es `quijote-10s.wav`, el mismo de la puerta de latencia.

**Comandos** (`package.json`):

| Comando | Qué hace |
| --- | --- |
| `pnpm --dir apps/desktop e2e:build` | Compila la copia de prueba en release, sin instalador |
| `pnpm --dir apps/desktop e2e` | Corre las pruebas con WebdriverIO |
| `pnpm --dir apps/desktop e2e:resources` | Mide la memoria y la CPU |

**Drivers.** `driver.ps1` lee del registro la versión de WebView2 y baja el `msedgedriver` de esa misma versión a `e2e/.cache/`. Si ya está, no usa la red. `wdio.conf.ts` arranca y cierra `tauri-driver`.

**Recorrido de una prueba:**

1. WebdriverIO abre la app con `tauri-driver`.
2. Se instala en la ventana `pill` un registro de los textos que muestra.
3. Una segunda copia de la app abre los ajustes, como en SPEC 05. La bandeja no se puede controlar con WebDriver.
4. Se pone el foco en «Reemplazar por», de la pestaña Diccionario. El texto se pega ahí y no se guarda.
5. `keys.ps1` comprueba que la ventana del frente es de la copia de prueba, y pulsa el atajo.
6. Se espera la entrada en `history.json`, y se comprueba el resultado.

- El paso 5 pregunta a Windows con `GetForegroundWindow`. `document.hasFocus()` no sirve: con el driver, devuelve `true` en todas las ventanas.
- Si la ventana del frente es otra, la prueba falla sin pulsar nada.
- Al terminar, también si falla, se sueltan las teclas y se restaura el texto que la persona tenía en el portapapeles.

### 3.3 Recursos

`resources.ps1` abre la copia de prueba con el modelo preciso, sin `tauri-driver`, y suma `dicta-desktop.exe` y todos sus procesos hijos de WebView2.

| Medida | Cómo | Límite |
| --- | --- | --- |
| CPU en reposo | 10 s de espera, y después el promedio de 60 s sin ventanas abiertas | Menos de 2 % de 4 núcleos |
| Memoria al dictar | Máximo de la memoria privada en 3 dictados seguidos, leída cada 100 ms, con los ajustes abiertos | 1 536 MB o menos |

- El porcentaje de CPU se calcula sobre 4 núcleos, la laptop de RNF-01. En la PC de desarrollo, con 16 hilos, el Administrador de tareas muestra un número menor.
- La memoria privada no cuenta dos veces lo que comparten los procesos, ni baja cuando Windows recorta la memoria de la app.
- Imprime las dos medidas y termina con código 1 si alguna pasa del límite.

### 3.4 Lista manual

`docs/pruebas-manuales.md` lleva los pasos y una tabla de resultados con fecha, versión de Windows, modelo y resultado.

| Prueba | Pasos | Pasa si |
| --- | --- | --- |
| Bloc de notas | Dictar con el micrófono y el modelo preciso la frase de abajo | El texto aparece en el cursor y tiene como máximo una palabra distinta |
| Sin Wi-Fi | Apagar el Wi-Fi, abrir la app, dictar en Bloc de notas, cambiar un ajuste y copiar del historial | Todo funciona y no aparece ningún error |

Frase, de unos 10 segundos:

> Buenos días, te escribo para confirmar la reunión del jueves a las diez de la mañana en la oficina de siempre. Avísame si necesitas que lleve algo más.

Las mayúsculas, los signos y los números en cifras no cuentan como diferencia.

## 4. Plan de implementación

Todo el trabajo va en la rama `spec-07-pruebas-de-extremo-a-extremo` y un solo PR hacia `master`. Cada paso es un commit con el patrón que usa la persona en las ramas de spec, por ejemplo `Modulo 5 | Step 1 implemented`. El título del PR sigue Conventional Commits y lleva los IDs.

Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan estos comandos:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo deny check`
- `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test`

**Antes de empezar:** el modelo preciso tiene que estar en la carpeta de datos. Se descarga en la pestaña Modelo.

**Pasos:**

1. **Medir la precisión.**
   - Crear `wer.rs` y `corpus.rs`, y el comando `wer`.
   - Crear `docs/adr/0027-medicion-de-precision-y-recursos.md` con el corpus, la regla y el resultado.
   - Agregar al README el comando para bajar el corpus.

   Pruebas en `crates/dicta-cli/tests/wer.rs`:
   - `rnf02_counts_changed_missing_and_extra_words`
   - `rnf02_ignores_case_and_punctuation_but_not_accents`
   - `rnf02_dictation_rule_ignores_fillers_repeats_and_digits`
   - `rnf02_strict_rule_counts_fillers`
   - `rnf02_converts_integers_to_spanish_words`
   - `rnf02_joins_clips_of_one_speaker_up_to_24_seconds`
   - `rnf02_limit_spreads_over_the_corpus`

   Verificación: `dicta-cli wer` con el corpus completo imprime el error con las dos reglas.
2. **Ajustar whisper.cpp, solo si el error pasa de 15 %.**
   - Probar los tres ajustes de la sección 3.1 con `--limit 40`. Medir con el corpus completo los que mejoren.
   - Dejar el primero que cumpla. El modelo rápido conserva sus parámetros.
   - Registrar en el ADR 0027 el error y la latencia de cada intento. La latencia sale de `bench --model` con el modelo preciso.
   - Si ninguno cumple, el trabajo se detiene aquí y la persona decide con esos números.
   - **Resultado (2026-12-28):** ninguno llegó a 15 %. El mejor, beam search, dio 16.03 %. La persona eligió usarlo y subir la meta de RNF-02 a 17 %.

   Prueba en `crates/dicta-adapters/tests/whisper.rs`, si cambia el código: `rnf02_only_the_accurate_model_uses_the_new_parameters`.

   Verificación: `dicta-cli wer` termina con código 0. Si el paso 1 ya cumplía, este paso no tiene commit.
3. **App de prueba.**
   - Agregar la feature `e2e`, `e2e.rs`, `tauri.e2e.conf.json` y el comando `e2e:build`.
   - Sumar a `ci.yml` un paso con `cargo clippy -p dicta-desktop --all-targets --features e2e -- -D warnings`.

   Prueba en `e2e.rs`: `rf02_wav_source_returns_the_file_audio`.

   Verificación: la copia de prueba se abre junto a la app normal, y `Ctrl+Alt+F11` pega el texto del Quijote en Bloc de notas sin usar el micrófono.
4. **Dictado en modo mantener.**
   - Crear `wdio.conf.ts`, `app.ts`, `keys.ps1`, `driver.ps1` y `dictation-hold.e2e.ts`.
   - Incluir `e2e/` en ESLint, Prettier y `tsc`.
   - Crear `docs/adr/0026-pruebas-de-extremo-a-extremo.md`.

   Pruebas con WebdriverIO:
   - `rf01_hold_hotkey_dictates_into_the_focused_field`: el campo contiene «en un lugar de la mancha».
   - `rf05_pill_shows_every_state`: Escuchando, Transcribiendo y Listo, en ese orden.
   - `rf04_restores_clipboard_after_paste`
   - `rf09_dictation_appears_in_history`: en la pestaña Historial.

   Verificación: `pnpm --dir apps/desktop e2e` pasa tres veces seguidas.
5. **Dictado en modo alternar.**
   - Crear `dictation-toggle.e2e.ts`.

   Prueba con WebdriverIO: `rf10_toggle_hotkey_starts_and_stops`. Después de la primera pulsación la píldora sigue en Escuchando con las teclas sueltas, y la segunda pega el texto.

   Verificación: `pnpm --dir apps/desktop e2e` pasa con los dos archivos.
6. **Recursos.**
   - Crear `resources.ps1` y el comando `e2e:resources`.
   - Completar el ADR 0027 con las dos medidas.

   Verificación: `pnpm --dir apps/desktop e2e:resources` termina con código 0.
7. **Lista manual y documentación.**
   - Crear `docs/pruebas-manuales.md`. La persona hace las dos pruebas y Claude anota el resultado.
   - Crear `docs/adr/0028-criterios-del-mvp.md`.
   - En la especificación:
     - Sección 2: el primer criterio pide solo Bloc de notas.
     - Sección 4: RNF-02 y RNF-05 dicen cómo se miden.
     - Sección 6.1: la copia de prueba y el comando `wer`, en el texto.
     - Sección 7: el corpus, `tauri-driver` y dónde corren las pruebas.
     - Sección 9: M5 cubre los dos primeros criterios del MVP, RNF-02 y RNF-05. El de instalar en menos de 3 minutos queda en M6.
   - En `README.md` y `CLAUDE.md`, los comandos nuevos y la instalación de `tauri-driver`.
   - En la plantilla de pull request, la casilla «Si cambia la app o los crates, `pnpm --dir apps/desktop e2e` pasa en Windows».

   Verificación: `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR.

La persona revisa y hace el merge del PR. Claude no hace merge.

## 5. Criterios de aceptación

**Precisión (RNF-02):**

- [x] `dicta-cli wer` con el corpus completo da 17.0 % o menos con la regla `Dictation`.
- [x] El ADR 0027 registra el error con las dos reglas y la latencia del modelo preciso.
- [x] Con un archivo de corpus distinto, el comando falla y dice que el SHA-256 no coincide.
- [x] Los parámetros del modelo rápido no cambian.

**Dictado automático (RF-01, RF-03, RF-04, RF-05, RF-09, RF-10):**

- [x] `pnpm --dir apps/desktop e2e` pasa tres veces seguidas en la PC de desarrollo.
- [x] Las pruebas pasan con el dicta-me de la persona abierto al mismo tiempo.
- [x] `settings.json` e `history.json` de la persona no cambian al correr las pruebas.
- [x] Si otra ventana está al frente, la prueba falla con un mensaje claro y no pulsa ninguna tecla.
- [x] Al terminar no quedan procesos de la copia de prueba, `tauri-driver` ni `msedgedriver`.
- [x] El texto que había en el portapapeles sigue ahí al terminar.

**Recursos (RNF-05):**

- [x] `pnpm --dir apps/desktop e2e:resources` mide menos de 2 % de CPU en reposo.
- [x] El mismo comando mide 1 536 MB o menos al dictar con el modelo preciso.

**Lista manual (RNF-04):**

- [x] Con el modelo preciso, la frase de 10 segundos aparece en Bloc de notas con una palabra distinta como máximo.
- [x] Con el Wi-Fi apagado, la app abre, dicta, cambia un ajuste y copia del historial.
- [x] `docs/pruebas-manuales.md` tiene los dos resultados con fecha.

**Código y documentación:**

- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] `crates/dicta-core/` no cambia.
- [x] `cargo tree -p dicta-desktop -e normal` sin la feature `e2e` no incluye `hound`.
- [x] El repositorio no contiene audios del corpus.
- [x] Las secciones 2, 4, 6.1, 7 y 9 de `docs/especificacion.md`, `CLAUDE.md`, `README.md` y la plantilla de pull request reflejan este spec.
- [x] `docs/adr/` contiene los ADR `0026` a `0028`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] `ci (windows-latest)`, `ci (macos-latest)` y `latency (windows-latest)` quedan en verde en el PR, que cita RNF-02 y RNF-05.

## 6. Decisiones

**Elegidas por la persona:**

- **Sí:** un solo spec para todo M5.
- **No:** dividirlo en pruebas automáticas y mediciones.
- **Sí:** el criterio de instalar y dictar en menos de 3 minutos pasa a M6, donde existe el instalador.
- **No:** un instalador sin firmar para ensayarlo en M5.
- **Sí:** un WAV fijo con una feature de Cargo. Solo cambia el micrófono.
- **No:** un micrófono virtual, que instala un controlador, ni dejar el dictado fuera de las pruebas automáticas.
- **Sí:** las pruebas de extremo a extremo corren solo en la PC de la persona.
- **No:** un workflow de CI, obligatorio o no.
- **Sí:** automatizar solo el dictado completo.
- **No:** automatizar los ajustes que persisten, el primer arranque ni los fallos.
- **Sí:** medir la precisión con CHM150 y una regla que no castiga muletillas, repeticiones ni cifras. Al dictar, quitarlas es una mejora.
- **No:** contar todo, ni usar grabaciones de la persona.
- **Sí:** si no se llega a 15 %, ajustar whisper.cpp y volver a medir. Si no basta, decide la persona.
- **No:** bajar la meta sin intentarlo, ni bloquear M5 hasta cambiar de modelo.
- **Sí:** beam search en el modelo preciso y una meta de 17 %, después de medir los tres ajustes (2026-12-28). El 15 % se fijó sin decir con qué audio.
- **Sí:** probar a mano solo en Bloc de notas. Word, Chrome y Slack salen del criterio del MVP.
- **No:** dejar esas tres apps pendientes para M6.
- **Sí:** hacer esa prueba con el modelo preciso, el mismo de RNF-02 (2026-12-28). El plan decía el rápido, y solo pasó 1 de 4 intentos.
- **Sí:** un script mide los recursos.
- **No:** anotarlos a mano desde el Administrador de tareas, donde un pico de segundos se pierde.

**Técnicas, con la opción más simple que respeta la especificación:**

- **Sí:** la precisión va primero en el plan. Es lo único que puede detener el módulo.
- **Sí:** el corpus completo y no una muestra. No hay que justificar qué audios se eligieron.
- **Sí:** unir fragmentos hasta 24 s. Whisper trabaja con ventanas de 30 s, y un dictado no dura 2 s.
- **No:** CIEMPIESS Test. Es radio, pesa cinco veces más y dio casi el mismo resultado.
- **Sí:** leer el corpus en Rust, con `parquet` y `claxon`. Se comprobó que leen los 2 663 audios.
- **No:** un script de Python o ffmpeg, que serían otros requisitos que instalar.
- **Sí:** otro identificador de Tauri para la copia de prueba. Separa los datos y la instancia única sin código nuevo.
- **Sí:** `tauri-driver`, como pide la especificación.
- **No:** `@wdio/tauri-service`. Su modo por defecto mete un servidor WebDriver dentro de la app.
- **Sí:** teclas reales con PowerShell. WebDriver solo escribe dentro de la página y no activa un atajo global.
- **Sí:** pegar en un campo de los ajustes. Ninguna otra app interviene, y se puede leer el resultado.
- **Sí:** la CI revisa con clippy que la feature `e2e` compila. No corre las pruebas, pero evita que el código se rompa sin que nadie lo note.
- **Sí:** commits con el patrón `Modulo 5 | Step N implemented`, como en los módulos anteriores.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| El modelo preciso no llega a 15 % ni con los ajustes. | Se mide en el primer paso. La persona decide antes de construir lo demás. |
| Beam search hace más lento el modelo preciso. | RNF-01 aplica al rápido, que no cambia. El ADR 0027 registra la latencia para decidir con datos. |
| La regla de precisión parece hecha a la medida para pasar. | Se fijó antes de la medición oficial. El comando imprime también el error estricto. |
| La prueba pega texto en otra app de la persona. | `keys.ps1` comprueba la ventana del frente antes de pulsar. El README pide no usar la PC durante la prueba. |
| Una prueba que falla deja Ctrl o Alt presionadas. | Las teclas se sueltan siempre al terminar. |
| El portapapeles tenía una imagen o archivos, y se pierden. | Solo se restaura el texto, igual que en la app (ADR 0014). El README lo advierte. |
| WebView2 se actualiza y `msedgedriver` deja de coincidir. | `driver.ps1` compara la versión en cada corrida y baja la que toca. |
| Se comprobó `tauri-driver` con peticiones directas, no con WebdriverIO 10. | El paso 4 empieza por abrir la sesión. Si falla con el protocolo BiDi, se fuerza WebDriver clásico. |
| Nadie corre las pruebas, porque no están en la CI. | La plantilla de pull request las pide. |
| La app se publica sin probar el pegado en Word, Chrome ni Slack. | La persona lo aceptó, y el ADR 0028 lo registra. Si el pegado falla, el texto queda en el historial (RNF-08). |
| La feature `e2e` llega a una versión publicada. | No está en `default`, y la copia de prueba usa otro identificador. |
| `Cargo.lock` cambia y la puerta de latencia tiene poco margen. | El workflow `latency` corre en el PR. |

## Lo que **no** está en este spec

- Pruebas en Word, Chrome y Slack.
- La prueba de instalar y dictar en menos de 3 minutos (M6).
- Pruebas automáticas de los ajustes, el primer arranque y los fallos.
- Pruebas de extremo a extremo en la CI o en macOS.
- Un modelo de voz más grande.
- Instalador, icono y firma (M6).

Cada uno de estos temas, si llega, va en su propio spec.
