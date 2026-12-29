# 0032. Instalador y publicación

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RNF-07

## Contexto

La especificación pedía un instalador NSIS firmado, publicado en GitHub Releases, y que una persona sin conocimientos técnicos lo instalara. No decía con qué certificado, quién publica, de dónde sale la versión ni cómo se avisa de las licencias del software que la app incluye.

Firmar cuesta dinero cada año o pide una reputación que un proyecto nuevo no tiene. Y ningún certificado accesible quita el aviso de SmartScreen desde el primer día.

## Decisión

**Sin firma.** La persona dueña del proyecto decidió publicar el instalador sin firmar. Esto cambia las secciones 2, 7, 9 y 10 de la especificación. El README y el texto de cada versión explican cómo pasar el aviso de Windows.

**Instalador** (`apps/desktop/src-tauri/tauri.conf.json`):

- Solo NSIS, en español y para la persona que lo abre (`currentUser`). No pide permisos de administrador.
- Si falta WebView2, lo descarga de Microsoft.
- No muestra una página de licencia. Sería un clic más, con un texto legal en inglés.

**Una sola versión.** Sale de `[workspace.package]` en `Cargo.toml`. `tauri.conf.json` y `package.json` ya no la repiten.

**Licencias de terceros.** `apps/desktop/scripts/licenses.mjs` genera `THIRD-PARTY-LICENSES.txt` en cada versión, y el instalador lo deja junto a la app. Tiene tres partes:

- Los crates de la app, con `cargo-about`. `about.toml` acepta las mismas licencias que `deny.toml`.
- whisper.cpp, con el `LICENSE` que trae `whisper-rs-sys`. `cargo-about` no lo ve, porque viene dentro de otro crate.
- Los paquetes de producción de la interfaz.

El archivo no entra al repositorio. Lo suma `tauri.release.conf.json`, que solo usa `release:build`: Tauri no compila si falta un recurso, y en desarrollo ese archivo no existe.

**Comprobación.** `release:check` falla si el instalador pasa de 50 MB, o si el ejecutable pide las librerías de C++ que un Windows limpio no trae (ADR 0029).

**Publicación** (`.github/workflows/release.yml`):

- El job `installer (windows-latest)` corre con cada tag `v*`, y en los PR que cambian algo que entra en el instalador. No es un check obligatorio, igual que `latency` (ADR 0016).
- El job `draft` corre solo con un tag. Crea un borrador con el instalador y su SHA-256, y es el único con permiso de escritura.
- Con un tag, el workflow falla si la versión no es la de `Cargo.toml` o si el commit no está en `master`.
- Con un tag, la compilación no usa la caché de los PR.
- Nada se publica hasta que una persona pulsa **Publish release**.

**Criterio del MVP.** El tercer criterio pasa a ser: «En un Windows limpio, instalar la app y hacer el primer dictado toma menos de 3 minutos». Se prueba en Windows Sandbox (`docs/pruebas-manuales.md`). Completa el ADR 0028.

Se descartan:

- Un certificado de Certum, uno OV o Azure Artifact Signing. SmartScreen puede avisar al principio con cualquiera de ellos.
- SignPath Foundation, gratis para código abierto. Exige que la app ya esté publicada y tenga cierta reputación.
- Publicar directo desde la CI, o compilar a mano en una PC.
- Incluir WebView2 en el instalador. Suma unos 127 MB y pasa de los 50 MB.
- Escribir la lista de licencias a mano. Quedaría vieja con la primera dependencia nueva.

## Consecuencias

- Windows muestra «Windows protegió su PC», y hacen falta dos clics más para instalar.
- Con el Control inteligente de aplicaciones activado, Windows 11 bloquea la app sin dar opción de abrirla. Sin firma no hay solución.
- Un antivirus puede marcar el instalador: no está firmado, y la app simula teclas y lee un atajo global. El SHA-256 publicado y el código abierto permiten comprobarlo.
- Nadie sin conocimientos técnicos probó la instalación antes de publicar. La persona dueña del proyecto lo aceptó.
- `tauri build` a secas genera un instalador sin el archivo de licencias. El que se publica sale siempre de `release:build`.
- `licenses` se llama con `run` (`pnpm --dir apps/desktop run licenses`), porque pnpm ya tiene un comando propio con ese nombre.
- Una licencia nueva hay que aceptarla en `deny.toml` y en `about.toml`. Si falta en la segunda, falla `installer`.
- Un instalador ya publicado no se cambia. Un error se corrige con otra versión.
