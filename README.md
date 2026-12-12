# dicta-me

Aplicación de escritorio de dictado por voz. Mantienes un atajo de teclado (Ctrl+Alt+Espacio), hablas, sueltas la tecla y el texto se pega donde está el cursor, en cualquier programa. La transcripción corre en tu equipo con Whisper: funciona sin internet y el audio nunca se guarda ni sale de la computadora.

- Plataformas: Windows 10 y 11 de 64 bits en el MVP; macOS en la siguiente fase. No hay versión para móviles.
- Idioma: español.
- Stack: núcleo en Rust y app de escritorio con Tauri 2 + React + TypeScript.

La especificación completa está en [`docs/especificacion.md`](docs/especificacion.md) y las decisiones de arquitectura en [`docs/adr/`](docs/adr/).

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
pnpm --dir apps/desktop tauri build
```

## Licencia

dicta-me se publica con licencia [MIT](LICENSE).
