# 0029. Compilación portable

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RNF-01, RNF-06, RNF-07

## Contexto

M6 publica un instalador que debe funcionar en cualquier Windows 10 u 11. La compilación de los módulos anteriores solo servía en la PC que la generaba:

- whisper.cpp se compila para el procesador de esa máquina (`GGML_NATIVE`). En otra computadora puede cerrarse con `Illegal instruction`.
- El ejecutable necesita `MSVCP140.dll` y `VCRUNTIME140.dll`, que un Windows recién instalado no trae. Ahí la app no abre.

La especificación no dice qué procesadores se aceptan, ni qué ve la persona si el suyo no sirve.

## Decisión

**Compilación** (`.cargo/config.toml`):

- `GGML_NATIVE = "OFF"`. whisper.cpp usa AVX2, FMA, F16C y BMI2, no lo que tenga la máquina que compila.
- `CMAKE_MSVC_RUNTIME_LIBRARY = "MultiThreaded"` y `target-feature=+crt-static`. Las librerías de C++ van dentro del ejecutable.
- Aplica a todas las compilaciones: desarrollo, CI, `latency` y el instalador. Lo que se mide es lo que se publica.

Esto completa el ADR 0012.

**Caché de la CI.** `latency.yml` ya no identifica el procesador ni lo pone en la clave de su caché. La compilación es la misma en cualquier runner. Esto cambia el ADR 0016.

**Procesador no compatible.** `cpu_supported`, en `crates/dicta-adapters/src/whisper.rs`, comprueba las cuatro instrucciones. En macOS siempre es `true`.

- `WhisperTranscriber::new` devuelve un error antes de llamar a whisper.cpp. Así `dicta-cli` también lo explica.
- La app lo comprueba antes de buscar el modelo. Nadie descarga 60 MB para una app que no va a funcionar.
- La app sigue abierta y sin dictado, como en los demás fallos de arranque (ADR 0020). La píldora muestra `Sin dictado: este procesador no es compatible`, y la bandeja queda gris con el mismo motivo.

Se descartan:

- Compilar para procesadores más viejos. La transcripción sería más lenta para todos.
- Varias versiones de whisper.cpp que se eligen al abrir (`GGML_CPU_ALL_VARIANTS`). Piden librerías dinámicas, y `whisper-rs-sys` las compila estáticas.
- Una compilación portable solo para el instalador. Se mediría una versión y se publicaría otra.
- Instalar el paquete redistribuible de Visual C++. Pide permisos de administrador, que RNF-07 prohíbe.

## Consecuencias

- dicta-me necesita un procesador con AVX2. Lo tienen los Intel Core desde 2013 y los AMD Ryzen. Algunos Celeron, Pentium y Atom posteriores no lo tienen.
- En la PC de desarrollo (Ryzen 7 5800X, 4 hilos, modelo rápido) la latencia no cambia: 1.24 s con la compilación anterior y 1.23 s con la portable.
- Un procesador con AVX-512 ya no lo aprovecha. El runner de la CI puede ser uno de ellos, y ahí el margen de RNF-01 era de 0.15 s (ADR 0016). El resultado con los dos cambios de este paso está en el ADR 0030.
- Con un procesador Ivy Bridge emulado (Intel SDE 10.17), que no tiene AVX2, `dicta-cli` explica el motivo y termina con código 1. La versión anterior se detiene en una instrucción que ese procesador no tiene.
- WebView2 no arranca dentro de ese emulador, ni siquiera con un procesador compatible. El aviso de la app se probó en una copia que siempre responde que el procesador no es compatible.
- El ejecutable solo depende de DLL de Windows.
- El `build.rs` de `whisper-rs-sys` no vigila estas variables. Quien cambie una debe limpiar ese crate, o Cargo reutiliza la compilación anterior. `.cargo/config.toml` da los comandos.
- La primera compilación después de este cambio vuelve a compilar todo el workspace en Windows, porque cambian los `rustflags`.
