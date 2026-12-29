# SPEC 08 — M6 · Instalador y publicación

> **Estado:** Implementado
> **Depende de:** SPEC 03, SPEC 04, SPEC 05, SPEC 06, SPEC 07
> **Fecha:** 2026-12-28
> **Requerimientos:** RF-03, RF-07, RNF-01, RNF-02, RNF-06, RNF-07
> **Objetivo:** Publicar dicta-me 0.1.0 en GitHub Releases con un instalador que funcione en un Windows limpio, no solo en la PC donde se compiló.

## 1. Por qué existe este spec

M5 comprobó que dicta-me cumple sus metas en la PC de desarrollo. Todavía no se puede dar a otra persona: hay que compilarla. M6 es el último módulo del MVP.

Hay varios puntos abiertos que este spec cierra:

- whisper.cpp se compila para el procesador de la máquina que compila (`GGML_NATIVE`). En otra computadora puede cerrarse con `Illegal instruction` (ADR 0029).
- El ejecutable necesita `MSVCP140.dll`, que un Windows recién instalado no trae. Ahí la app no abre (ADR 0029).
- El VAD no se ejecuta, aunque está configurado (ADR 0027). whisper-rs llama a `whisper_full_with_state`, y whisper.cpp solo lo aplica en `whisper_full` (ADR 0030).
- La especificación pide un instalador firmado. La persona decidió publicarlo sin firma (ADR 0032).
- La app usa el icono de Tauri.

**Mediciones previas.** Se hicieron el 2026-12-28 en la PC de desarrollo (Ryzen 7 5800X), con código desechable y el modelo rápido:

| Qué se midió | Resultado |
| --- | --- |
| Instalador NSIS | 3.2 MB |
| Latencia con 4 hilos y sin pegado, compilación actual y portable | 1.24 s y 1.23 s |
| DLL del ejecutable portable | Solo las de Windows. Desaparece `MSVCP140.dll` |
| Coste del VAD con 10 s de audio | 0.02 s con 1 hilo y 0.07 s con 4 |
| 10 s de ruido bajo, sin voz | Sin VAD escribe «y». Con VAD no escribe nada |

La latencia portable falta medirla en el runner de la CI. Ahí el margen es de 0.15 s (ADR 0016), así que va primero en el plan.

## 2. Alcance

**Entra:**

- Compilación portable: whisper.cpp para cualquier procesador con AVX2, y las librerías de C++ dentro del ejecutable.
- Aviso al abrir la app en un procesador sin AVX2.
- El VAD se ejecuta en cada dictado.
- Casilla «Abrir dicta-me al iniciar Windows» en Ajustes → General, apagada por defecto.
- Icono propio, elegido entre tres propuestas.
- Instalador NSIS en español, sin permisos de administrador y sin firma.
- Archivo con las licencias de terceros, generado en cada versión e instalado con la app.
- Workflow que compila el instalador con un tag `v*` y deja un borrador en GitHub Releases.
- Prueba de instalación y primer dictado en Windows Sandbox.
- Documentación: secciones 2, 3, 4, 5, 6, 7, 9 y 10 de la especificación, `CLAUDE.md`, `README.md` y `docs/pruebas-manuales.md`.
- Cuatro ADR en `docs/adr/`, del `0029` al `0032`.

**Fuera de alcance (para specs futuros):**

- Firma de código, con cualquier certificado.
- Actualización automática, o avisar que hay una versión nueva.
- Instalador para macOS, y procesadores ARM.
- Versión para procesadores sin AVX2.
- Microsoft Store, winget y MSI.
- Cambiar el modelo por defecto, que sigue siendo el rápido.
- Prueba con una persona sin conocimientos técnicos.
- Página web del proyecto.

## 3. Modelo de datos

Los identificadores van en inglés y los comentarios en español. `dicta-core` no cambia. El formato de `settings.json` y `history.json` tampoco.

**Archivos nuevos o con cambios:**

| Archivo | Contenido |
| --- | --- |
| `.cargo/config.toml` | Compilación portable |
| `crates/dicta-adapters/src/whisper.rs` | VAD y `cpu_supported` |
| `crates/dicta-adapters/tests/whisper.rs` | Pruebas nuevas |
| `apps/desktop/src-tauri/src/autostart.rs` | Comandos del inicio con Windows |
| `apps/desktop/src-tauri/src/main.rs`, `state.rs`, `notices.rs` y `tray.rs` | Procesador no compatible y comandos nuevos |
| `apps/desktop/src-tauri/Cargo.toml` y `deny.toml` | `tauri-plugin-autostart` |
| `apps/desktop/src-tauri/tauri.conf.json` | Datos del instalador, sin `version` |
| `apps/desktop/src-tauri/tauri.release.conf.json` | Suma el archivo de licencias |
| `apps/desktop/src-tauri/icons/` | `icon.svg` y los tamaños que genera `tauri icon` |
| `apps/desktop/src/ipc/commands.ts` y `events.ts` | Comandos y aviso nuevos |
| `apps/desktop/src/viewmodels/useAutostart.ts` | ViewModel de la casilla |
| `apps/desktop/src/viewmodels/pillState.ts` | Texto del aviso nuevo |
| `apps/desktop/src/components/settings/GeneralTab.tsx` | Casilla |
| `apps/desktop/scripts/licenses.mjs` | Genera el archivo de licencias |
| `apps/desktop/scripts/check-installer.ps1` | Comprueba el tamaño y las DLL |
| `apps/desktop/package.json` | Comandos `licenses`, `release:build` y `release:check`, sin `version` |
| `about.toml` y `about.hbs` | Configuración y plantilla de `cargo-about` |
| `.github/workflows/release.yml` | Instalador y borrador de la versión |
| `.github/workflows/latency.yml` | La caché deja de depender del procesador |
| `.github/release-template.md` | Texto de cada versión |
| `.gitignore` | `THIRD-PARTY-LICENSES.txt` |

**Dependencias nuevas:**

| Paquete | Dónde | Uso |
| --- | --- | --- |
| `tauri-plugin-autostart` 2.7 | `dicta-desktop` | Registrar la app en el inicio de Windows. La 3.0 todavía es alpha. |
| `cargo-about` 0.9.3 | Herramienta de la CI y de desarrollo | Licencias de los crates |

### 3.1 Compilación portable

`.cargo/config.toml` suma estas líneas y conserva las que ya tiene:

```toml
[env]
GGML_NATIVE = "OFF" # whisper.cpp usa AVX2, FMA, F16C y BMI2, no lo que tenga esta PC
CMAKE_MSVC_RUNTIME_LIBRARY = "MultiThreaded"

[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

- Aplica a todas las compilaciones: desarrollo, CI, `latency` y el instalador. Lo que se mide es lo que se publica.
- `latency.yml` pierde el paso «Identificar el procesador» y su clave de caché. La compilación ya no depende del runner.

**Procesador no compatible:**

```rust
/// El procesador tiene las instrucciones con las que se compila whisper.cpp.
pub fn cpu_supported() -> bool; // AVX2, FMA, F16C y BMI2. En macOS siempre es `true`.
```

- `WhisperTranscriber::new` devuelve `CoreError::Transcription` si es `false`. Así `dicta-cli` también lo explica.
- `start_dictation` lo comprueba antes de buscar el modelo. Nadie descarga 60 MB para una app que no va a funcionar.
- Se suman `StartError::UnsupportedCpu`, `StartFailure::UnsupportedCpu` y el aviso `cpuUnsupported`.

| Lugar | Texto |
| --- | --- |
| Píldora, en rojo | `Sin dictado: este procesador no es compatible` |
| Bandeja, con el icono gris | `dicta-me: sin dictado. Este procesador no es compatible` |

### 3.2 VAD

```rust
/// Tramo con voz, en muestras de 16 kHz.
pub struct SpeechSpan { pub start: usize, pub end: usize }

/// Une los tramos con voz igual que whisper.cpp. Sin tramos, devuelve un audio vacío.
pub fn keep_speech(samples: &[f32], spans: &[SpeechSpan]) -> Vec<f32>;
```

- `WhisperTranscriber` guarda un `WhisperVadContext` detrás de un `Mutex`. Se crea en `new`, con 1 hilo, y se reutiliza en cada dictado.
- `transcribe` busca los tramos con voz, los une con `keep_speech` y pasa ese audio a whisper.cpp.
- `keep_speech` sigue las reglas de `whisper_full`: alarga 0.1 s cada tramo, menos el último, y pone 0.1 s de silencio entre dos.
- Los parámetros son los de whisper.cpp, como dice el ADR 0013: umbral de 0.5, voz de 250 ms o más, y 30 ms de margen.
- Si no hay voz, devuelve un texto vacío sin llamar al modelo. La sesión avisa `NoSpeech`, como hoy.
- Desaparecen `set_vad_model_path` y `enable_vad`, que no hacían nada.

### 3.3 Inicio con Windows

| Comando | Devuelve |
| --- | --- |
| `get_autostart()` | `bool`, leído de Windows |
| `set_autostart(enabled)` | El valor ya aplicado, o un error si Windows no lo permite |

- Windows es la única fuente de verdad. No se guarda nada en `settings.json`: la persona también puede apagarlo en el Administrador de tareas, y las dos copias se contradirían.
- Cambiarlo no reinicia la sesión de dictado.
- La casilla vuelve a leer el valor cuando la ventana recupera el foco.
- Al iniciar con Windows, la app queda en la bandeja sin abrir ninguna ventana. Si falta el modelo o el atajo está ocupado, abre la misma ventana que en cualquier arranque.
- El desinstalador de Tauri ya borra esta entrada del registro.

| Lugar | Texto |
| --- | --- |
| Grupo y casilla, en General | `Inicio` · `Abrir dicta-me al iniciar Windows` |
| Error | `No se pudo cambiar el inicio con Windows` |

### 3.4 Instalador

`tauri.conf.json` cambia así:

```json
{
  "bundle": {
    "targets": ["nsis"],
    "publisher": "Juda Alector",
    "copyright": "© 2026 Juda Alector. Licencia MIT",
    "shortDescription": "Dictado por voz sin internet",
    "homepage": "https://github.com/jalector/dicta-me",
    "windows": {
      "nsis": {
        "installMode": "currentUser",
        "languages": ["Spanish"],
        "installerIcon": "icons/icon.ico"
      }
    }
  }
}
```

- **Versión.** Sale solo de `[workspace.package]` en `Cargo.toml`. `tauri.conf.json` y `package.json` dejan de repetirla.
- **WebView2.** Si falta, el instalador lo descarga de Microsoft. Es el modo por defecto de Tauri.
- **Datos de la persona.** Una versión nueva conserva los modelos, los ajustes y el historial. El desinstalador ofrece una casilla para borrarlos, apagada por defecto.
- **Sin página de licencia.** Sería un clic más con un texto legal en inglés.

**Licencias de terceros.** `licenses.mjs` escribe `apps/desktop/src-tauri/THIRD-PARTY-LICENSES.txt` con tres partes:

1. Los crates que lleva la app, con `cargo-about`. `about.toml` acepta las mismas licencias que `deny.toml`.
2. whisper.cpp, con el archivo `LICENSE` que trae `whisper-rs-sys`.
3. Las dependencias de producción de la interfaz, con el archivo de licencia de cada paquete.

El archivo no entra al repositorio. `tauri.release.conf.json` lo suma al instalador:

```json
{ "bundle": { "resources": { "THIRD-PARTY-LICENSES.txt": "THIRD-PARTY-LICENSES.txt" } } }
```

Va en un archivo aparte porque Tauri no compila si falta un recurso, y en desarrollo no existe.

**Comandos** (`package.json`):

| Comando | Qué hace |
| --- | --- |
| `pnpm --dir apps/desktop licenses` | Genera el archivo de licencias |
| `pnpm --dir apps/desktop release:build` | Genera las licencias y compila el instalador |
| `pnpm --dir apps/desktop release:check` | Falla si el instalador pasa de 50 MB, o si el ejecutable pide `MSVCP*`, `VCRUNTIME*` o `VCOMP*` |

### 3.5 Publicación

`release.yml` tiene dos jobs:

| Job | Cuándo corre | Qué hace |
| --- | --- | --- |
| `installer (windows-latest)` | Con un tag `v*`, y en los PR que cambian la app, los crates, `.cargo/`, `Cargo.lock` o este workflow | `release:build` y `release:check`. Guarda el instalador como artefacto. |
| `draft` | Solo con un tag `v*` | Crea el borrador de la versión con el instalador |

- Solo el job `draft` tiene permiso de escritura, `contents: write`.
- Con un tag, el workflow falla si la versión no es la de `Cargo.toml` o si el commit no está en `master`.
- El borrador se crea con `gh release create --draft`. Nada se publica hasta que la persona pulsa **Publish release**.
- `installer` no es un check obligatorio en la protección de `master`, igual que `latency` (ADR 0016).
- El archivo se llama `dicta-me_0.1.0_x64-setup.exe`.

`release-template.md` es el texto de cada versión. Lleva requisitos, pasos para instalar, el aviso de SmartScreen y el SHA-256 del instalador.

**Pasos del aviso de Windows,** iguales en la versión y en el README:

> Windows muestra «Windows protegió su PC» porque el instalador no está firmado. Pulsa **Más información** y después **Ejecutar de todas formas**.

### 3.6 Prueba de instalación

Se suma a `docs/pruebas-manuales.md` y se repite antes de cada versión.

| Dato | Valor |
| --- | --- |
| Dónde | Windows Sandbox: un Windows limpio que se borra al cerrarlo |
| Empieza el reloj | Al abrir el instalador ya descargado |
| Termina el reloj | Al aparecer el texto del primer dictado en el paso 3 del primer arranque |
| Modelo | Rápido |
| Pasa si | Son menos de 3 minutos y no hizo falta instalar nada más |

El tercer criterio de «El MVP está terminado cuando» pasa a decir:

> En un Windows limpio, instalar la app y hacer el primer dictado toma menos de 3 minutos.

## 4. Plan de implementación

El trabajo va en la rama `spec-08-instalador-y-publicacion` y un solo PR hacia `master`. Cada paso es un commit con el patrón que usa la persona en las ramas de spec, por ejemplo `Modulo 6 | Step 1 implemented`. El título del PR sigue Conventional Commits y lleva los IDs.

Al final de cada paso, después de `pnpm --dir apps/desktop build`, pasan estos comandos:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo deny check`
- `pnpm --dir apps/desktop lint` y `pnpm --dir apps/desktop test`

**Antes de empezar:** la persona activa Windows Sandbox, que hoy no está en su PC. Pide permisos de administrador y reiniciar:

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName "Containers-DisposableClientVM" -All
```

**Pasos:**

1. **Transcripción portable y con VAD.**
   - Cambiar `.cargo/config.toml` y simplificar `latency.yml`.
   - Agregar a `whisper.rs` `SpeechSpan`, `keep_speech`, el `WhisperVadContext` y `cpu_supported`.
   - Agregar `UnsupportedCpu` y el aviso `cpuUnsupported` a la app.
   - Medir otra vez la precisión del modelo preciso y la latencia de los dos modelos.
   - Crear `docs/adr/0029-compilacion-portable.md`, que completa el ADR 0012 y cambia la caché del ADR 0016.
   - Crear `docs/adr/0030-vad-en-el-adaptador.md` con los resultados. Completa los ADR 0013 y 0027.
   - Abrir el PR como borrador, para que corra `latency`.
   - Si la mediana pasa de 3.00 s dos veces seguidas, medir también sin el VAD para saber cuál de los dos cambios la sube. El trabajo se detiene y la persona decide con esos números.

   Pruebas en `crates/dicta-adapters/tests/whisper.rs`:
   - `rf03_keep_speech_joins_spans_like_whisper_cpp`
   - `rf03_keep_speech_without_spans_is_empty`
   - `rf03_keep_speech_stays_inside_the_audio`
   - `rf03_noise_without_voice_returns_empty_text`, con `#[ignore]` porque necesita los modelos.
   - `rnf06_supported_cpu_loads_the_model_check`: con un procesador compatible, `new` sigue y falla por el modelo que falta.

   Pruebas en `src-tauri` y con Vitest:
   - `rf01_classifies_start_errors`, `rf05_maps_notices_to_payload` y `rf06_tray_view_for_every_status`, con los valores nuevos.
   - `rnf06_unsupported_cpu_notice_is_an_error`, con Vitest.

   Verificación:
   - `latency (windows-latest)` pasa, y `dumpbin /dependents` ya no muestra `MSVCP140.dll`.
   - `dicta-cli wer` con el corpus completo termina con código 0.
   - Con el emulador Intel SDE y un procesador sin AVX2 (`sde64 -ivb`), `dicta-cli bench` termina con el mensaje en español y no con `Illegal instruction`.
2. **Inicio con Windows e icono.**
   - Crear `autostart.rs` y `useAutostart.ts`, y agregar la casilla a `GeneralTab.tsx`.
   - Sumar `tauri-plugin-autostart` a los wrappers de `tauri` en `deny.toml`.
   - Crear `docs/adr/0031-inicio-con-windows.md`.
   - Claude dibuja tres propuestas de icono en SVG y las muestra a 256, 32 y 16 px, en color y en gris. La persona elige una.
   - Guardar la elegida como `icons/icon.svg` y generar los tamaños con `tauri icon`. Borrar las carpetas de Android e iOS que crea ese comando.

   Pruebas con Vitest:
   - `rf07_shows_the_autostart_value_from_windows`
   - `rf07_changes_autostart`
   - `rf07_explains_an_autostart_error`
   - `rf07_reads_autostart_again_on_focus`

   Verificación:
   - Con la app compilada, activar la casilla agrega `dicta-me` a «Aplicaciones de arranque» del Administrador de tareas, y apagarla lo quita.
   - La bandeja muestra el icono nuevo, y se distingue el gris de la pausa.
3. **Instalador, publicación y documentación.**
   - Cambiar `tauri.conf.json`, y crear `tauri.release.conf.json`, `licenses.mjs`, `check-installer.ps1`, `about.toml` y `about.hbs`.
   - Dejar la versión solo en `Cargo.toml`.
   - Crear `release.yml` y `release-template.md`.
   - Crear `docs/adr/0032-instalador-y-publicacion.md`.
   - En la especificación:
     - Sección 2: instalador sin firma, y el tercer criterio de la sección 3.6 de este spec.
     - Sección 3: RF-07 suma el inicio con Windows.
     - Sección 4: RNF-06 pide un procesador con AVX2.
     - Sección 5: la casilla en la pestaña General y el aviso del procesador.
     - Sección 6: el inicio con Windows en el texto de 6.1, y los archivos nuevos en 6.5.
     - Sección 7: empaquetado sin firma en Windows, `cargo-about` y `tauri-plugin-autostart`.
     - Sección 9: contenido y criterio de terminado de M6.
     - Sección 10: SmartScreen sin firma, y procesadores sin AVX2.
   - En el README, una sección «Instalar» al principio, para personas sin conocimientos técnicos, y una sección «Publicar una versión».
   - En `CLAUDE.md`, los comandos nuevos y dónde vive la versión.
   - En `docs/pruebas-manuales.md`, la prueba de la sección 3.6 de este spec.

   Verificación:
   - `release:build` y `release:check` terminan con código 0.
   - `ci (windows-latest)`, `ci (macos-latest)`, `latency (windows-latest)` e `installer (windows-latest)` quedan en verde en el PR.
   - El artefacto de `installer` se instala en Windows Sandbox, y la app dicta ahí.

La persona revisa y hace el merge del PR. Claude no hace merge, no sube el tag y no publica.

**Después del merge,** la persona publica la versión:

1. Sube el tag `v0.1.0` sobre `master`. La CI crea el borrador.
2. Copia el instalador del borrador a Windows Sandbox y comprueba que instala y dicta.
3. Pulsa **Publish release**.
4. En un Windows Sandbox nuevo, descarga el instalador con Edge desde la página pública y hace la prueba con el reloj.
5. Claude anota el resultado y marca los criterios en la rama `docs/rnf-07-spec-08-implementado`, con su propio PR.

Si la prueba con el reloj falla, se corrige en una versión `0.1.1`. No se cambia un instalador ya publicado.

## 5. Criterios de aceptación

**Compilación portable (RNF-01, RNF-06):**

- [x] `GGML_NATIVE` está en `OFF` en el `CMakeCache.txt` de whisper.cpp.
- [x] El ejecutable no depende de `MSVCP*`, `VCRUNTIME*` ni `VCOMP*`.
- [x] `latency (windows-latest)` da una mediana de 3.00 s o menos con la compilación portable y el VAD.
- [x] Con un procesador emulado sin AVX2, `dicta-cli` explica el motivo y no se cierra con `Illegal instruction`.

**VAD (RF-03, RNF-02):**

- [x] Un dictado en silencio muestra «No se reconoció ninguna voz» y no escribe nada.
- [x] `dicta-cli wer` con el corpus completo da 17.0 % o menos con la regla `Dictation`.
- [x] El ADR 0030 registra la precisión del modelo preciso y la latencia de los dos modelos con el VAD.
- [x] `pnpm --dir apps/desktop e2e` pasa en la PC de desarrollo.
- [x] `pnpm --dir apps/desktop e2e:resources` termina con código 0.

**Inicio con Windows (RF-07):**

- [x] En una instalación nueva la casilla está apagada.
- [x] Con la casilla activa, al reiniciar Windows aparece el icono en la bandeja sin abrir ninguna ventana, y el atajo dicta.
- [x] Al apagarla en el Administrador de tareas, la casilla también aparece apagada.
- [x] Al desinstalar, `dicta-me` desaparece de «Aplicaciones de arranque».
- [x] El formato de `settings.json` no cambia.

**Instalador (RNF-07):**

- [x] Mide 50 MB o menos.
- [x] No pide permisos de administrador.
- [x] Todas sus pantallas están en español.
- [x] «Aplicaciones instaladas» muestra `dicta-me`, la versión `0.1.0`, el editor `Juda Alector` y el icono propio.
- [x] Instalar encima de la misma versión conserva los modelos, los ajustes y el historial.
- [x] Desinstalar sin marcar la casilla conserva la carpeta de datos. Marcándola, la borra.
- [x] La carpeta de instalación tiene `THIRD-PARTY-LICENSES.txt`, y el archivo menciona whisper.cpp, Tauri y React.

**Código y documentación:**

- [x] Pasan todas las pruebas nombradas en el plan, cada una con su ID como prefijo.
- [x] `crates/dicta-core/` no cambia.
- [x] La versión aparece solo en `Cargo.toml` y `Cargo.lock`.
- [x] `icons/` ya no tiene el logo de Tauri.
- [x] Las secciones 2, 3, 4, 5, 6, 7, 9 y 10 de `docs/especificacion.md`, `CLAUDE.md`, `README.md` y `docs/pruebas-manuales.md` reflejan este spec.
- [x] `docs/adr/` contiene los ADR `0029` a `0032`, cada uno con las secciones Contexto, Decisión y Consecuencias.
- [x] `ci (windows-latest)`, `ci (macos-latest)`, `latency (windows-latest)` e `installer (windows-latest)` quedan en verde en el PR, que cita RNF-07.

**Publicación, después del merge:**

- [ ] El tag `v0.1.0` crea un borrador con el instalador y su SHA-256, sin publicarlo.
- [ ] Un tag con otra versión hace fallar el workflow y no crea ningún borrador.
- [ ] La versión 0.1.0 está publicada en GitHub Releases.
- [ ] En Windows Sandbox, con el instalador descargado de la página pública, el primer dictado llega en menos de 3 minutos.
- [ ] `docs/pruebas-manuales.md` tiene ese resultado con fecha y tiempo.
- [ ] Los tres criterios de «El MVP está terminado cuando» están marcados en la especificación.

## 6. Decisiones

**Elegidas por la persona:**

- **No:** firmar el instalador. La app se publica solo en GitHub Releases. Cambia la especificación, que lo pedía firmado.
- **No:** Certum (49 €), un certificado OV (150 a 300 USD al año) ni Azure Artifact Signing. SmartScreen puede avisar al principio con cualquiera de ellos.
- **No:** SignPath Foundation, gratis para código abierto. Exige que la app ya esté publicada y tenga cierta reputación.
- **Sí:** el modelo por defecto sigue siendo el rápido. Cierra la duda que dejó el ADR 0028.
- **No:** el preciso por defecto. Triplica la descarga, y con 4 hilos tarda 4.9 s en la PC de desarrollo.
- **Sí:** arreglar el VAD dentro de este spec.
- **No:** arreglarlo antes en un PR propio, ni después de publicar.
- **Sí:** Claude propone tres iconos en SVG y la persona elige.
- **Sí:** un tag crea un borrador, y la persona publica.
- **No:** publicar directo desde la CI, ni compilar a mano en la PC.
- **Sí:** la primera versión es la 0.1.0. Dice que todavía puede cambiar.
- **Sí:** probar la instalación solo en Windows Sandbox, sin otra persona. Cambia el tercer criterio del MVP.
- **Sí:** avisar en un procesador sin AVX2.
- **No:** compilar para procesadores más viejos. La transcripción sería más lenta para todos.
- **Sí:** la opción de abrir con Windows, apagada por defecto.
- **Sí:** el editor es Juda Alector, el titular de `LICENSE`.
- **Sí:** tres pasos de implementación. El primer plan tenía ocho.
- **Sí:** generar las licencias de terceros en cada versión.
- **No:** un archivo escrito a mano, ni publicar sin él.

**Técnicas, con la opción más simple que respeta la especificación:**

- **Sí:** la misma compilación portable en todas partes. La alternativa es medir una versión y publicar otra.
- **No:** varias versiones de whisper.cpp que se eligen al abrir (`GGML_CPU_ALL_VARIANTS`). Pide librerías dinámicas, y `whisper-rs-sys` compila estáticas.
- **Sí:** incluir las librerías de C++ en el ejecutable.
- **No:** instalar el paquete redistribuible de Visual C++. Pide permisos de administrador, que RNF-07 prohíbe.
- **Sí:** el VAD con `WhisperVadContext`, que whisper-rs ya ofrece.
- **No:** llamar a `whisper_full` con `whisper-rs-sys`. Sería código `unsafe` propio.
- **Sí:** el VAD con 1 hilo. Con 4 tarda el triple.
- **Sí:** el inicio con Windows se lee del sistema y no de `settings.json`. Dos copias del mismo dato se contradicen.
- **Sí:** comandos propios para el inicio con Windows. La interfaz no llama a plugins del sistema.
- **No:** LTO ni `strip` en `[profile.release]`, pendientes desde M1. El instalador ya mide 3.2 MB, y alargan la compilación.
- **No:** incluir WebView2 en el instalador. Suma unos 127 MB y pasa de los 50 MB.
- **Sí:** una sola versión, en `Cargo.toml`. Tauri la lee de ahí.
- **Sí:** compilar el instalador también en los PR. Un workflow que solo corre con un tag falla el día de publicar.
- **Sí:** commits con el patrón `Modulo 6 | Step N implemented`, como en los módulos anteriores.

## 7. Riesgos

| Riesgo | Mitigación |
| --- | --- |
| La compilación portable pasa de 3 s en el runner, que hoy puede usar AVX-512. | Se mide en el primer paso. Si no cumple, la persona decide antes de construir lo demás. |
| SmartScreen asusta y la persona no instala. | El README y la versión explican los dos clics. La persona aceptó publicar sin firma. |
| Un Windows 11 con Control inteligente de aplicaciones bloquea la app sin dar opción de abrirla. | No hay solución sin firma. El README lo advierte. |
| Un antivirus marca el instalador: no está firmado, y la app simula teclas y lee un atajo global. | La versión publica el SHA-256, y el código es público. Si pasa, se reporta como falso positivo. |
| El VAD recorta el inicio de una palabra. | Usa el margen de whisper.cpp. La precisión se mide otra vez con el corpus completo. |
| El VAD sube el error del modelo preciso. | El ADR 0027 ya midió 16.48 % con el VAD, por debajo del 17 %. |
| Cargo no vuelve a compilar whisper.cpp al cambiar `GGML_NATIVE`, porque su `build.rs` no vigila esa variable. | El cambio de `rustflags` obliga a compilar todo en Windows. El criterio revisa `CMakeCache.txt`. |
| Un procesador sin AVX2 cierra la app antes de que llegue a comprobarlo. | Se prueba con un procesador emulado. |
| El micrófono no llega a Windows Sandbox. | Windows lo comparte por defecto. Se comprueba en el paso 3, antes de publicar. |
| Falta WebView2 en Windows Sandbox y su descarga consume el tiempo. | Entra en los 3 minutos a propósito: en Windows 10 puede pasar lo mismo. |
| Activar la casilla desde `tauri dev` registra el ejecutable de desarrollo. | La casilla está apagada por defecto. El README lo advierte. |
| Nadie sin conocimientos técnicos probó la instalación. | La persona lo aceptó, y el ADR 0032 lo registra. |
| Este spec mezcla transcripción, un ajuste nuevo y empaquetado. | Lo que toca la transcripción va junto en el primer paso, separado de la app y del instalador. |

## Lo que **no** está en este spec

- Firma de código.
- Actualización automática y avisos de versiones nuevas.
- Instalador para macOS y procesadores ARM.
- Procesadores sin AVX2.
- Microsoft Store, winget y MSI.
- Cambiar el modelo por defecto.
- Prueba con una persona sin conocimientos técnicos.
- Página web del proyecto.

Cada uno de estos temas, si llega, va en su propio spec.
