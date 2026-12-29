# dicta-me

Aplicación de escritorio de dictado por voz. Mantienes un atajo de teclado (Ctrl+Alt+Espacio), hablas, sueltas la tecla y el texto se pega donde está el cursor, en cualquier programa. La transcripción corre en tu equipo con Whisper: funciona sin internet y el audio nunca se guarda ni sale de la computadora.

- Plataformas: Windows 10 y 11 de 64 bits en el MVP; macOS en la siguiente fase. No hay versión para móviles.
- Idioma: español.
- Stack: núcleo en Rust, CLI de medición `dicta-cli` y app de escritorio con Tauri 2 + React + TypeScript.

La especificación completa está en [`docs/especificacion.md`](docs/especificacion.md) y las decisiones de arquitectura en [`docs/adr/`](docs/adr/).

## Instalar

Necesitas Windows 10 u 11 de 64 bits, un micrófono y un procesador con AVX2, que tienen los Intel Core desde 2013 y los AMD Ryzen. La primera vez hace falta internet, para bajar el modelo de voz (unos 60 MB). Después funciona sin conexión.

1. Entra a la [última versión](https://github.com/jalector/dicta-me/releases/latest) y descarga el archivo que termina en `x64-setup.exe`.
2. Abre el archivo. Windows muestra «Windows protegió su PC» porque el instalador no está firmado. Pulsa **Más información** y después **Ejecutar de todas formas**.
3. Sigue los pasos del instalador. No pide permisos de administrador.
4. Abre dicta-me. La primera vez te guía para bajar el modelo, probar el micrófono y hacer un dictado.

Para dictar, pon el cursor donde quieras escribir, mantén **Ctrl+Alt+Espacio**, habla y suelta. El icono de dicta-me queda junto al reloj. Al pulsarlo se abre un menú con el historial, los ajustes y la opción de salir.

**Si algo no funciona:**

- **Windows bloquea la app y no muestra «Ejecutar de todas formas».** Tu equipo tiene activado el Control inteligente de aplicaciones, que no acepta instaladores sin firma. dicta-me no se puede instalar ahí.
- **dicta-me dice «Sin dictado: este procesador no es compatible».** El procesador no tiene AVX2.
- **Quieres quitarla.** Abre **Configuración → Aplicaciones → Aplicaciones instaladas**, busca `dicta-me` y pulsa **Desinstalar**. Tus ajustes, tu historial y los modelos se conservan, salvo que marques la casilla para borrarlos.

El resto de este documento es para quien quiera compilar dicta-me o cambiar su código.

## Prerrequisitos

Las versiones exactas de Rust, Node y pnpm están fijadas en el repositorio. Instala estas herramientas antes de compilar.

### Windows

1. [rustup](https://rustup.rs/) con el toolchain MSVC (la opción por defecto en Windows).
2. [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con la carga de trabajo "Desarrollo para el escritorio con C++".
3. [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). Ya viene instalado en Windows 11; en Windows 10 puede hacer falta instalarlo.
4. CMake y LLVM, para compilar whisper.cpp y generar sus bindings (ADR 0012):

   ```bash
   winget install Kitware.CMake
   winget install LLVM.LLVM
   ```

   Abre una terminal nueva después de instalarlos.

5. Node.js `24.24.0` exacto, la versión de `.node-version`. Con una versión anterior, las pruebas de la interfaz no corren. Instálalo con [nvm-windows](https://github.com/coreybutler/nvm-windows):

   ```bash
   nvm install 24.24.0
   nvm use 24.24.0
   ```

6. pnpm, activado con Corepack:

   ```bash
   corepack enable pnpm
   ```

7. cargo-deny:

   ```bash
   cargo install --locked cargo-deny
   ```

8. cargo-llvm-cov, para medir la cobertura del núcleo. rustup instala el componente `llvm-tools-preview` que necesita, porque está en `rust-toolchain.toml`:

   ```bash
   cargo install --locked cargo-llvm-cov --version 0.9.4
   ```

9. tauri-driver, solo para las pruebas de extremo a extremo:

   ```bash
   cargo install --locked tauri-driver --version 2.2.0
   ```

10. cargo-about, solo para compilar el instalador:

    ```bash
    cargo install --locked cargo-about --version 0.9.3 --features cli
    ```

### macOS

1. Xcode Command Line Tools:

   ```bash
   xcode-select --install
   ```

2. [rustup](https://rustup.rs/).
3. CMake, para compilar whisper.cpp. Xcode Command Line Tools ya trae libclang para los bindings:

   ```bash
   brew install cmake
   ```

4. Node.js `24.24.0` exacto, la versión de `.node-version`. Con una versión anterior, las pruebas de la interfaz no corren. Instálalo con [nvm](https://github.com/nvm-sh/nvm):

   ```bash
   nvm install 24.24.0
   nvm use 24.24.0
   ```

5. pnpm, activado con Corepack:

   ```bash
   corepack enable pnpm
   ```

6. cargo-deny:

   ```bash
   cargo install --locked cargo-deny
   ```

7. cargo-llvm-cov, para medir la cobertura del núcleo. rustup instala el componente `llvm-tools-preview` que necesita, porque está en `rust-toolchain.toml`:

   ```bash
   cargo install --locked cargo-llvm-cov --version 0.9.4
   ```

### Comprobar la instalación

```bash
rustup --version
cargo --version
cargo deny --version
cargo llvm-cov --version   # cargo-llvm-cov 0.9.4
node --version   # v24.24.0
pnpm --version
cmake --version
clang --version   # Windows: LLVM; macOS: Xcode Command Line Tools
```

## Modelos

La app transcribe con whisper.cpp, sin internet. Necesita dos archivos en la carpeta `models/` de su carpeta de datos:

- Windows: `%APPDATA%\io.github.jalector.dictame\models\`
- macOS: `~/Library/Application Support/io.github.jalector.dictame/models/`

| Archivo | Uso | URL de descarga | Bytes | SHA-256 |
| --- | --- | --- | --- | --- |
| `ggml-base-q5_1.bin` | Modelo rápido (por defecto) | https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin | 59 707 625 | `422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898` |
| `ggml-small-q5_1.bin` | Modelo preciso (opcional) | https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin | 190 085 487 | `ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb` |
| `ggml-silero-v6.2.0.bin` | Detección de voz (VAD Silero) | https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin | 885 098 | `2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987` |

La app los descarga sola. Si faltan, al abrirla aparece la ventana de primer arranque: eliges el modelo, y mientras baja puedes probar el micrófono. Cada archivo se comprueba con su SHA-256. Si la descarga se corta, sigue desde donde quedó. El otro modelo se descarga después, en la pestaña Modelo de los ajustes.

dicta-me solo usa internet para esas descargas. Para usar `dicta-cli` sin abrir la app, o en un equipo sin internet, copia los archivos a mano en esa carpeta:

Windows (PowerShell):

```powershell
$models = "$env:APPDATA\io.github.jalector.dictame\models"
New-Item -ItemType Directory -Force $models | Out-Null
Invoke-WebRequest https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin -OutFile "$models\ggml-base-q5_1.bin"
Invoke-WebRequest https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin -OutFile "$models\ggml-silero-v6.2.0.bin"
Get-FileHash "$models\*.bin" -Algorithm SHA256
```

macOS:

```bash
models="$HOME/Library/Application Support/io.github.jalector.dictame/models"
mkdir -p "$models"
curl -L -o "$models/ggml-base-q5_1.bin" https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin
curl -L -o "$models/ggml-silero-v6.2.0.bin" https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin
shasum -a 256 "$models"/*.bin
```

Compara cada hash con la tabla. Si no coincide, borra el archivo y vuelve a bajarlo. Para el modelo preciso, repite el comando con `ggml-small-q5_1.bin`.

## Ajustes

Abre la ventana con **Ajustes** o **Historial**, en el menú del icono de la bandeja. También se abre al iniciar dicta-me por segunda vez, y al arrancar si otra app ya usa el atajo. Si falta el modelo, en su lugar aparece el primer arranque.

| Pestaña | Qué se puede hacer |
| --- | --- |
| General | Cambiar el atajo, elegir entre mantenerlo presionado o pulsarlo para empezar y terminar, y abrir dicta-me al iniciar Windows |
| Audio | Elegir el micrófono |
| Modelo | Elegir entre el rápido y el preciso, y descargar el que falte |
| Diccionario | Agregar, editar y borrar reemplazos, por ejemplo «punto y aparte» por un salto de línea |
| Historial | Ver y copiar los últimos 20 textos dictados |

Cada cambio se guarda y se aplica al instante, sin reiniciar la app. Si hay un dictado en curso, se aplica al terminar.

Un atajo lleva Ctrl, Alt o Win con otra tecla, o es una tecla F1 a F24. En un teclado en español, `Ctrl+Alt` equivale a AltGr: un atajo como `Ctrl+Alt+Q` o `Ctrl+Alt+2` impide escribir `@` mientras dicta-me está abierto.

Mientras se descarga un modelo se sigue dictando con el actual. Al terminar, la app cambia sola al nuevo.

La casilla «Abrir dicta-me al iniciar Windows» registra el ejecutable que está abierto. No la actives desde `tauri dev`: quedaría registrado el de desarrollo.

## Comandos

`pnpm --dir apps/desktop build` va antes de los comandos de Cargo: la app de Tauri no compila sin la carpeta `apps/desktop/dist/`.

```bash
# Antes de Cargo (desde la raíz)
pnpm --dir apps/desktop install
pnpm --dir apps/desktop build

# Rust
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov -p dicta-core --fail-under-lines 70
cargo deny check

# Interfaz y app (desde la raíz)
pnpm --dir apps/desktop lint
pnpm --dir apps/desktop test
pnpm --dir apps/desktop tauri dev
pnpm --dir apps/desktop tauri build --no-bundle

# Instalador (desde la raíz; solo Windows)
pnpm --dir apps/desktop release:build
pnpm --dir apps/desktop release:check

# Pruebas de extremo a extremo y recursos (desde la raíz; solo Windows)
pnpm --dir apps/desktop e2e:build
pnpm --dir apps/desktop e2e
pnpm --dir apps/desktop e2e:resources

# CLI de medición (desde la raíz; necesita los modelos, ver "Modelos" en el README)
cargo run --release -p dicta-cli -- bench --audio crates/dicta-adapters/tests/fixtures/quijote-10s.wav --no-paste
cargo run --release -p dicta-cli -- dictate
cargo test -p dicta-adapters -- --ignored   # micrófono, escritorio y modelos
```

`dicta-cli bench` dicta el audio fijo 5 veces, después de una corrida de calentamiento, e imprime la latencia de cada fase. Termina con código 1 si la mediana pasa de 3 s (RNF-01). `--no-paste` evita pegar el texto en la terminal.

`dicta-cli dictate` cuenta 3 segundos para que cambies a la ventana donde quieres el texto (por ejemplo, Bloc de notas), graba 10 s con el micrófono y pega ahí lo que dictaste.

### Precisión

`dicta-cli wer` mide el error de palabras del modelo preciso (RNF-02) con [CHM150](https://huggingface.co/datasets/carlosdanielhernandezmena/chm150_asr), un corpus de habla espontánea de México de la UNAM, con licencia CC BY-SA 4.0. Baja el archivo a mano, fuera del repositorio. Mide 110 058 240 bytes.

Windows (PowerShell):

```powershell
$corpus = "$env:USERPROFILE\Downloads\chm150.parquet"
Invoke-WebRequest https://huggingface.co/datasets/carlosdanielhernandezmena/chm150_asr/resolve/67d0db9951c388407ea75dda64e83bd533409e26/chm150_asr/train-00000-of-00001.parquet -OutFile $corpus
cargo run --release -p dicta-cli -- wer --corpus $corpus
```

macOS:

```bash
corpus="$HOME/Downloads/chm150.parquet"
curl -L -o "$corpus" https://huggingface.co/datasets/carlosdanielhernandezmena/chm150_asr/resolve/67d0db9951c388407ea75dda64e83bd533409e26/chm150_asr/train-00000-of-00001.parquet
cargo run --release -p dicta-cli -- wer --corpus "$corpus"
```

El comando comprueba el SHA-256 del archivo (`f4a516b4bb69050897457428907f5df1c04ad89901aa83340ad68b68c05e7fe5`) y necesita el modelo preciso en la carpeta de datos. Tarda unos 18 minutos y termina con código 1 si el error pasa de 17 %. Con `--limit 40` mide una muestra en unos 2 minutos, sin aplicar el límite.

### Pruebas de extremo a extremo

Solo en Windows. Abren la app, pulsan el atajo con teclas reales y comprueban que el texto llegue al cursor, a la píldora y al historial. Usan una copia de prueba con su propia carpeta de datos, así que tus ajustes y tu historial no cambian (ADR 0026).

1. `e2e:build` compila la copia de prueba en `target/release/dicta-desktop.exe`.
2. `e2e` corre las pruebas en unos 20 segundos. La primera vez baja el driver que corresponde a tu versión de WebView2.
3. `e2e:resources` mide la memoria y la CPU con el modelo preciso, en unos 90 segundos. Termina con código 1 si pasan de RNF-05.

Ten en cuenta:

- **No uses el teclado ni el ratón mientras corren.** Si otra ventana queda al frente, la prueba falla sin pulsar nada.
- **El portapapeles solo conserva texto.** Si tenías copiada una imagen o unos archivos, se pierden.
- **La copia de prueba no sirve para dictar.** Se ve igual que la app normal y queda en la misma ruta, pero ignora el micrófono y siempre escribe el mismo texto. Para volver a la normal, corre `pnpm --dir apps/desktop tauri build --no-bundle`.
- Los modelos se copian de la carpeta de datos de la app normal. Descarga antes el que haga falta en **Ajustes → Modelo**.

La lista de pruebas a mano está en [`docs/pruebas-manuales.md`](docs/pruebas-manuales.md).

## Publicar una versión

La CI compila el instalador y deja un borrador en GitHub Releases. Una persona lo prueba y lo publica (ADR 0032).

1. Cambia la versión en `[workspace.package]`, dentro de `Cargo.toml`. Es el único lugar donde se escribe. Corre `cargo check` para actualizar `Cargo.lock`, y súbelo todo en un PR.
2. Con el PR en `master`, crea y sube el tag:

   ```bash
   git switch master
   git pull
   git tag v0.1.0
   git push origin v0.1.0
   ```

   El workflow «Instalador» falla si el tag no coincide con la versión o si el commit no está en `master`.
3. Abre el borrador en la página de versiones y descarga el instalador.
4. Haz las pruebas de [`docs/pruebas-manuales.md`](docs/pruebas-manuales.md) con ese archivo.
5. Pulsa **Publish release**.

No cambies el instalador de una versión publicada. Si tiene un error, publica otra versión.

Para probar el instalador antes de subir el tag:

- `release:build` genera las licencias de terceros y deja el instalador en `target/release/bundle/nsis/`.
- `release:check` comprueba que mida 50 MB o menos, y que la app no pida librerías que un Windows limpio no trae.
- Cada PR que cambia la app guarda además su instalador como artefacto del workflow «Instalador».
- `pnpm --dir apps/desktop run licenses` genera solo el archivo de licencias. Lleva `run` porque pnpm tiene un comando propio con ese nombre.

## Licencia

dicta-me se publica con licencia [MIT](LICENSE).
