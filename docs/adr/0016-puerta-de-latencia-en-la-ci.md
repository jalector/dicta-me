# 0016. Puerta de latencia medida con dicta-cli

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RNF-01, RNF-03

## Contexto

RNF-01 pide que el texto se inserte en 3 s o menos para 10 s de audio, con el modelo rápido, en una laptop de 4 núcleos sin GPU. M4 no empieza hasta cumplirlo (sección 9 de la especificación). La especificación no dice:

- Con qué herramienta se mide, ni qué audio se usa.
- En qué máquina se mide. La PC de desarrollo (Ryzen 7 5800X de 8 núcleos con RTX 3080 Ti) no representa una laptop de 4 núcleos sin GPU.
- Cómo se resume el resultado de varias corridas.

## Decisión

**Herramienta.** Crate nuevo `crates/dicta-cli`, una segunda raíz de composición solo para medir:

- Arma una `DictationSession` real con `WhisperTranscriber` y `system_inserter()`, y mide el mismo camino que la app.
- El atajo es simulado: la CLI guarda el callback de la sesión y envía `Pressed` y `Released`. Los ajustes son `Settings::default()` y el historial vive en memoria.
- `bench` dicta un WAV fijo de 16 kHz mono: su `AudioSource` devuelve ese audio en `stop`. Hace una corrida de calentamiento que no cuenta y luego `--runs` corridas (5 por defecto).
- `dictate` cuenta hacia atrás para que la persona cambie de ventana, graba con el micrófono real durante `--seconds` y pega ahí.
- `--no-paste` cambia el pegado por uno que no hace nada, para medir en local sin pegar en la terminal.
- La lógica pura (mediana, fases, comparación del texto y lectura del WAV) vive en `src/lib.rs` y se prueba en `tests/`. `src/main.rs` solo lee los argumentos con clap.
- La CLI nunca escribe audio en disco (RNF-03).

**Medida.** La latencia de una corrida va desde enviar `Released` hasta recibir `StateChanged(Idle)`. Incluye detener, transcribir, aplicar el diccionario, guardar en el historial y pegar con su espera de 250 ms. Cargar el modelo no cuenta: ocurre una vez, al arrancar. Los eventos de la sesión la dividen en tres fases:

| Fase | Desde | Hasta |
| --- | --- | --- |
| Detener | `Released` | `StateChanged(Transcribing)` |
| Transcribir | `StateChanged(Transcribing)` | `StateChanged(Inserting)` |
| Pegar | `StateChanged(Inserting)` | `StateChanged(Idle)` |

**Criterio.** La puerta pasa si la mediana de las 5 corridas es de 3.00 s o menos. `bench` termina con código 1 en cualquiera de estos casos:

- La mediana pasa de 3.00 s.
- Una corrida no termina en `Idle` o pasa por `Error` antes.
- El texto transcrito queda vacío.
- Con `--expect`, el texto no contiene la frase, sin distinguir mayúsculas ni signos de puntuación.

**Audio fijo.** `crates/dicta-adapters/tests/fixtures/quijote-10s.wav`: 10 s de *Don Quijote de la Mancha*, capítulo 1, desde "En un lugar de la Mancha", en una lectura de LibriVox de dominio público. Su `README.md` da el origen y el comando que lo generó.

**Máquina.** La puerta se mide en la CI, en un runner `windows-latest` de 4 vCPU sin GPU, con el workflow `.github/workflows/latency.yml`:

- Se lanza a mano (`workflow_dispatch`) y en cada `pull_request` hacia `master` que cambia `crates/dicta-adapters/**`, `crates/dicta-cli/**`, `Cargo.lock` o el propio workflow.
- Tiene un solo job, `latency (windows-latest)`. No es un check obligatorio en la protección de `master`: hacerlo obligatorio cambiaría el ADR 0006 y alargaría los PR de la interfaz.
- Guarda los modelos en la caché de GitHub con una clave que incluye sus SHA-256. Si no están en caché, baja el modelo rápido y el VAD de Hugging Face, y siempre comprueba su SHA-256.
- La clave de la caché de Rust incluye el modelo del procesador y sus instrucciones. whisper.cpp se compila para el procesador del runner (`GGML_NATIVE`), y reutilizar esa compilación en otro puede terminar con `Illegal instruction`.
- Corre `cargo run --release -p dicta-cli -- bench` con el audio fijo, `--runs 5`, `--expect "en un lugar de la mancha"` y `--summary "$GITHUB_STEP_SUMMARY"`, así que la tabla queda en el resumen del job.
- No usa `--no-paste`: la medición incluye el pegado.

Se descartan:

- Medir en la PC de desarrollo con 4 hilos. El Ryzen 7 5800X es más rápido por núcleo que una laptop y daría un número optimista.
- Medir solo en una laptop real. No se repite sola en cada PR.
- Exigir que las 5 corridas queden en 3 s o menos. Una corrida lenta por ruido del runner compartido tumbaría la puerta.
- Un binario dentro de `dicta-adapters` o un ejemplo de cargo. `dicta-adapters` sigue siendo solo una librería.
- Llamar a los adaptadores uno por uno. No mediría la sesión ni sus hilos.
- Voz sintética de Windows como audio fijo (demasiado limpia y con licencia poco clara) o la voz de la persona (quedaría pública en el repositorio).

## Consecuencias

- La CLI y la app comparten la sesión y los adaptadores: una mejora de latencia en uno se ve en el otro.
- Mediciones en la PC de desarrollo (Ryzen 7 5800X, 8 hilos, `--no-paste`, compilación release):
  - Antes de corregir las banderas de CMake (ADR 0012): mediana de 8.40 s, con whisper.cpp sin optimizar.
  - Después: mediana de 0.74 s, casi toda en la fase Transcribir.
- Primera corrida en `windows-latest` (4 hilos, con pegado), en el PR #6 de M3: **mediana de 2.85 s, la puerta pasa**.

  | Corrida | Detener | Transcribir | Pegar | Total |
  | --- | --- | --- | --- | --- |
  | 1 | 0.00 s | 2.67 s | 0.25 s | 2.92 s |
  | 2 | 0.00 s | 2.61 s | 0.25 s | 2.86 s |
  | 3 | 0.00 s | 2.60 s | 0.25 s | 2.85 s |
  | 4 | 0.00 s | 2.57 s | 0.25 s | 2.83 s |
  | 5 | 0.00 s | 2.58 s | 0.25 s | 2.83 s |
  | **Mediana** | 0.00 s | 2.60 s | 0.25 s | **2.85 s** |

  El runner pudo usar el portapapeles y enviar Ctrl+V: la fase "Pegar" es la espera de 250 ms antes de restaurar. El margen es de 0.15 s. Un cambio que haga más lenta la transcripción puede tumbar la puerta.
- El runner compartido tiene ruido. Si la puerta falla por poco, el workflow se lanza otra vez; dos fallos seguidos cuentan como fallo.
- Si el runner no puede usar el portapapeles o enviar Ctrl+V, `bench` dice en qué fase falló. En ese caso el workflow usa `--no-paste`, y a la mediana se le suma la fase "Pegar" medida con `dictate` en la PC de desarrollo.
