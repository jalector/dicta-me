# 0012. Compilación de whisper.cpp con CMake y LLVM

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RF-03, RNF-01

## Contexto

`dicta-adapters` usa whisper-rs para la voz a texto. Su crate de sistema, whisper-rs-sys, compila whisper.cpp desde el código fuente con CMake y genera los bindings de Rust con bindgen, que necesita libclang (LLVM).

SPEC 03 proponía evitar LLVM con `WHISPER_DONT_GENERATE_BINDINGS`, que copia los bindings que trae el crate. En la práctica, whisper-rs-sys 0.15.0 trae bindings generados en Linux con los tipos de glibc. Con el toolchain MSVC, sus comprobaciones de tamaño no compilan:

```
error[E0080]: attempt to compute `12_usize - 16_usize`, which would overflow
    ["Size of _G_fpos_t"][::std::mem::size_of::<_G_fpos_t>() - 16usize];
```

Si bindgen no encuentra libclang, el `build.rs` de whisper-rs-sys usa esos mismos bindings y falla igual. En Windows, compilar whisper-rs exige LLVM.

Además, whisper-rs y whisper-rs-sys se publican con licencia Unlicense, que `deny.toml` no permitía. Y en el perfil dev, CMake compila whisper.cpp en Debug, varias veces más lento al transcribir.

## Decisión

- CMake y LLVM son prerrequisitos de desarrollo en Windows: `winget install Kitware.CMake` y `winget install LLVM.LLVM`. En macOS basta `brew install cmake`: Xcode Command Line Tools ya trae libclang.
- bindgen genera los bindings en cada compilación, para la plataforma que compila. No se usa `WHISPER_DONT_GENERATE_BINDINGS`.
- clang-sys encuentra libclang en la carpeta por defecto de LLVM (`C:\Program Files\LLVM\bin`), sin variables de entorno.
- `.cargo/config.toml` documenta esta dependencia para quien compile el workspace.
- El `Cargo.toml` raíz pone `opt-level = 3` para `whisper-rs` y `whisper-rs-sys` en el perfil dev. Así CMake compila whisper.cpp optimizado también en `cargo build` y `tauri dev`.
- `deny.toml` permite `Unlicense`: es una dedicación al dominio público, compatible con distribuir dicta-me bajo MIT (ADR 0002).

Se descartan:

- Los bindings incluidos en el crate: no compilan con MSVC.
- Versionar bindings propios de cada plataforma con un `[patch]` de whisper-rs-sys. Es frágil al subir de versión, y generarlos también necesita LLVM.

## Consecuencias

- Quien compila en Windows instala CMake y LLVM, y abre una terminal nueva. El README los lista en los prerrequisitos.
- Los runners `windows-latest` y `macos-latest` de GitHub ya traen CMake, LLVM y clang. La CI no cambia.
- La primera compilación de whisper.cpp tarda alrededor de un minuto. `Swatinem/rust-cache` la guarda en la CI.
- Los bindings siempre corresponden a la versión de whisper.cpp que trae whisper-rs-sys, fijada en `Cargo.lock`.
