# 0013. Audio y transcripción con whisper.cpp y VAD Silero

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RF-02, RF-03, RNF-01, RNF-03

## Contexto

La especificación pide transcribir con whisper.cpp en CPU y usar su VAD para recortar silencios (sección 7). No dice:

- Qué VAD usar. El VAD de whisper.cpp es Silero y necesita un segundo archivo de modelo, que la especificación no menciona.
- Qué hacer con los segmentos de baja confianza. En silencio o con ruido, Whisper inventa frases como "Subtítulos realizados por la comunidad de Amara.org" o anotaciones como `[Música]`.
- Cuándo cargar el modelo y con cuántos hilos.

## Decisión

**Transcripción** (`crates/dicta-adapters/src/whisper.rs`):

- El VAD es el Silero de whisper.cpp, con `ggml-silero-v6.2.0.bin`: la versión más reciente del repositorio `ggml-org/whisper-vad`. Se usa con los parámetros por defecto de whisper.cpp.
- El archivo del VAD vive junto a los modelos de voz, en `{data_dir}/models/`. RF-08 también lo descarga y verifica su SHA-256.
- `WhisperTranscriber::new` carga el modelo y crea un estado de whisper.cpp una sola vez. `transcribe` reutiliza el estado detrás de un `Mutex`. Cargar el modelo no cuenta en la latencia.
- Parámetros:
  - Búsqueda greedy con `best_of` 1.
  - Idioma `es`, sin traducir y sin marcas de tiempo.
  - `suppress_blank` y `suppress_nst` activos.
  - El `initial_prompt` que manda la sesión.
- Hilos: los núcleos disponibles, de 1 a 8. whisper.cpp casi no gana velocidad con más de 8.
- Solo CPU: whisper-rs se compila sin las features `cuda`, `vulkan`, `metal` ni `coreml`.
- `keep_confident` descarta un segmento en tres casos:
  - Su `no_speech_prob` es mayor que 0.6.
  - Su texto normalizado es una de las seis frases de `HALLUCINATIONS`.
  - Su texto va entre corchetes o entre paréntesis.
- Si no queda ningún segmento, el texto es vacío y la sesión avisa `NoSpeech`.

Se descartan:

- Un VAD propio por energía. Es menos preciso que Silero y es código que mantener.
- Transcribir sin VAD. Los silencios alargan la transcripción y producen frases inventadas.
- Usar solo el umbral de `no_speech`. Se colarían las frases típicas de Amara.org.

## Consecuencias

- La app necesita dos archivos de modelo en vez de uno. El README da las URLs y los SHA-256, y M4 los descarga juntos.
- Una frase de la lista dictada sola, como "Gracias por ver", se descarta. Es raro dictarla sola, y la sesión avisa `NoSpeech`.
- El modelo se carga al crear el adaptador: la app tarda en arrancar lo que tarda en cargar, menos de 1 s con el modelo rápido.
- El filtro es una función pura y se prueba sin modelos. La transcripción real se prueba con `cargo test -p dicta-adapters -- --ignored`.
