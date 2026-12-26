# 0027. Medición de precisión y recursos

- Estado: Aceptada
- Fecha: 2026-12-24
- Requerimientos: RNF-02, RNF-05

## Contexto

RNF-02 pide un error de palabras de 15 % o menos en español conversacional con el modelo preciso. RNF-05 pide 1.5 GB de RAM o menos al dictar y menos de 2 % de CPU en reposo. Ninguna de las dos metas se había medido. La especificación no dice:

- Con qué audio se mide la precisión, ni qué cuenta como error. Las transcripciones de habla espontánea conservan muletillas y repeticiones que Whisper suele quitar.
- Cómo se miden la memoria y la CPU.

Este ADR cubre primero la precisión. La parte de recursos se completa en el paso 6 de SPEC 07.

## Decisión

**Corpus.** CHM150, de la UNAM: habla espontánea del centro de México, grabada con micrófono.

- Son 2 663 fragmentos de 150 personas, 1.64 horas y 13 161 palabras. La licencia es CC BY-SA 4.0.
- El archivo se baja a mano con el comando del README, en una revisión fija. No entra al repositorio.
- `dicta-cli wer` comprueba su SHA-256 antes de medir, con `has_sha256` de `dicta-adapters`, la misma función que verifica los modelos.

**Audios** (`crates/dicta-cli/src/corpus.rs`). Los fragmentos duran unos 2 s, mucho menos que un dictado. Se ordenan por `audio_id` y se unen los seguidos de una misma persona, con 0.4 s de silencio entre ellos, hasta 24 s con los silencios incluidos. Salen 373 audios.

**Error de palabras** (`crates/dicta-cli/src/wer.rs`). Es la distancia de edición entre las palabras de la referencia y las del resultado. El total suma los errores de todos los audios y los divide entre todas las palabras de la referencia. Hay dos reglas:

- `Strict` solo quita mayúsculas y signos.
- `Dictation` decide RNF-02. Se aplica igual a la referencia y al resultado, en este orden:
  1. Quita mayúsculas y signos. Los acentos cuentan.
  2. Pasa a palabras los enteros de 0 a 999 999. La coma o el punto de los miles se ignoran: `1,000` es `mil`.
  3. Quita las muletillas: `e`, `eh`, `em`, `eem`, `ehm`, `um`, `uhm`, `hm`, `m`, `mm`, `mmm`, `om`, `am`, `ah` y `este`.
  4. Junta las palabras seguidas repetidas.

La regla se fijó en SPEC 07, antes de la medición oficial. El comando imprime siempre los dos errores.

**Comando** (`dicta-cli wer`):

- Usa `WhisperTranscriber` directamente, sin la sesión: el atajo, el diccionario y el pegado no cambian el texto que se compara.
- Transcribe los audios de uno en uno y siempre en el mismo orden. whisper.cpp conserva su generador aleatorio entre un audio y el siguiente, y otro orden podría cambiar el resultado.
- Con el corpus completo termina con código 1 si el error `Dictation` pasa de 15 %. Con `--limit` mide una muestra repartida por el corpus y no aplica la puerta.

**Resultado.** Medido el 2026-12-24 en la PC de desarrollo (Ryzen 7 5800X, 8 hilos) con `ggml-small-q5_1.bin`:

| Configuración | Error `Dictation` | Error `Strict` | Latencia, 10 s de audio | RNF-02 |
| --- | --- | --- | --- | --- |
| Greedy con `best_of` 1 (ADR 0013) | 16.89 % (2 141 de 12 679) | 20.55 % (2 704 de 13 161) | 2.36 s | No cumple |

La latencia es la mediana de `dicta-cli bench --no-paste` con el modelo preciso.

Se descartan:

- Una muestra del corpus. Habría que justificar qué audios se eligieron.
- CIEMPIESS Test. Es radio, pesa cinco veces más y dio casi el mismo resultado en las mediciones previas.
- Contar todo como error. Al dictar, quitar una muletilla es una mejora.
- Grabaciones de la persona. Quedarían públicas o no se podrían repetir.
- Transcribir varios audios a la vez. Con 8 hilos en total solo ahorra un 10 % del tiempo.
- Un script de Python o ffmpeg para leer el corpus. Serían otros requisitos que instalar.

## Consecuencias

- La medición tarda unos 15 minutos en la PC de desarrollo y no corre en la CI. Se repite a mano cuando cambian el modelo o los parámetros de whisper.cpp.
- `dicta-cli` suma `parquet` y `claxon`. La app no los incluye.
- Las diferencias de escritura cuentan como error aunque la palabra sea la misma, como `okey` y `ok`.
- El modelo rápido no se mide como criterio: RNF-02 solo aplica al preciso.
