# 0027. Medición de precisión y recursos

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RNF-02, RNF-05

## Contexto

RNF-02 pedía un error de palabras de 15 % o menos en español conversacional con el modelo preciso. RNF-05 pide 1.5 GB de RAM o menos al dictar y menos de 2 % de CPU en reposo. Ninguna de las dos metas se había medido. La especificación no dice:

- Con qué audio se mide la precisión, ni qué cuenta como error. Las transcripciones de habla espontánea conservan muletillas y repeticiones que Whisper suele quitar.
- Cómo se miden la memoria y la CPU.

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
- Con el corpus completo termina con código 1 si el error `Dictation` pasa de 17 %. Con `--limit` mide una muestra repartida por el corpus y no aplica la puerta.

**Resultado.** Medido entre el 2026-12-24 y el 2026-12-26 en la PC de desarrollo (Ryzen 7 5800X, 8 hilos) con `ggml-small-q5_1.bin`. SPEC 07 permitía probar tres ajustes de whisper.cpp:

| Configuración | Error `Dictation` | Error `Strict` | Latencia, 10 s de audio |
| --- | --- | --- | --- |
| Greedy con `best_of` 1 (ADR 0013) | 16.89 % (2 141 de 12 679) | 20.55 % (2 704 de 13 161) | 2.46 s |
| **Beam search con `beam_size` 5** | **16.03 % (2 033)** | **19.65 % (2 586)** | **2.73 s** |
| Margen de 200 ms en el VAD | Igual que greedy, en 40 audios | Igual que greedy | 2.50 s |
| Los dos juntos | Igual que beam search, en 40 audios | Igual que beam search | 2.77 s |

La latencia es la mediana de `dicta-cli bench --no-paste` con el modelo preciso, medida seguida para las cuatro configuraciones. Entre un día y otro varía unas décimas.

El margen no cambia nada porque hoy el VAD no se ejecuta: whisper-rs 0.16 llama a `whisper_full_with_state`, y whisper.cpp solo aplica el VAD en `whisper_full`. El arreglo va en un cambio aparte. Con código desechable que sí lo ejecuta, beam search da:

| VAD funcionando, con beam search | Error `Dictation` | Error `Strict` | Latencia, 10 s de audio |
| --- | --- | --- | --- |
| Margen de 30 ms, el de whisper.cpp | 16.48 % (2 089) | 20.12 % (2 648) | 2.99 s |
| Margen de 200 ms | 16.37 % (2 076) | 20.07 % (2 642) | 3.20 s |

**Parámetros.** El modelo preciso usa beam search con `beam_size` 5. El rápido conserva greedy con `best_of` 1. Esto cambia el ADR 0013 solo para el modelo preciso. `sampling`, en `crates/dicta-adapters/src/whisper.rs`, elige según el nombre del archivo del modelo. Así la app, `wer` y `bench --model` usan los mismos parámetros.

**Meta.** RNF-02 pasa de 15 % a 17 %, con este corpus y la regla `Dictation`. Ningún ajuste llegó a 15 %, y la persona eligió cambiar la meta con estos números:

- El 15 % se fijó sin decir con qué audio. CHM150 es habla espontánea, más difícil que un dictado normal.
- El 17 % deja lugar para arreglar el VAD, que sube el error a 16.48 %.

**Recursos** (`apps/desktop/e2e/resources.ps1`). `pnpm --dir apps/desktop e2e:resources` abre la copia de prueba (ADR 0026) con el modelo preciso. Suma `dicta-desktop.exe` y todos sus procesos de WebView2:

| Medida | Cómo | Límite | Resultado (2026-12-28) |
| --- | --- | --- | --- |
| CPU en reposo | 10 s de espera, y después el promedio de 60 s sin ventanas abiertas | Menos de 2 % de 4 núcleos | 0.07 % |
| Memoria al dictar | Máximo en 3 dictados seguidos de 10 s, leído cada 100 ms, con los ajustes abiertos | 1 536 MB o menos | 1 320 MB |

- El porcentaje se calcula sobre 4 núcleos, la laptop de RNF-01.
- La memoria es la privada. No cuenta dos veces lo que comparten los procesos, ni baja cuando Windows recorta la memoria de la app.
- La app usa 1 114 MB de esos 1 320, y WebView2 el resto. En reposo son 938 y 147 MB.
- El comando termina con código 1 si alguna medida pasa del límite. También si otra copia de prueba ya está abierta, porque la nueva se cerraría sola.

Se descartan:

- Mantener el 15 %. M5 quedaría abierto hasta tener un modelo mejor.
- Un modelo más grande. Podría cumplir, pero aumenta la descarga, la latencia y la memoria, y está fuera del alcance de SPEC 07.
- Una muestra del corpus. Habría que justificar qué audios se eligieron.
- CIEMPIESS Test. Es radio, pesa cinco veces más y dio casi el mismo resultado en las mediciones previas.
- Contar todo como error. Al dictar, quitar una muletilla es una mejora.
- Grabaciones de la persona. Quedarían públicas o no se podrían repetir.
- Transcribir varios audios a la vez. Con 8 hilos en total solo ahorra un 10 % del tiempo.
- Un script de Python o ffmpeg para leer el corpus. Serían otros requisitos que instalar.
- Leer los recursos en el Administrador de tareas. Un pico de segundos se pierde.

## Consecuencias

- La medición tarda unos 18 minutos en la PC de desarrollo y no corre en la CI. Se repite a mano cuando cambian el modelo o los parámetros de whisper.cpp.
- La medición de recursos tarda unos 90 segundos, y mientras corre no se puede usar el equipo.
- Quedan unos 216 MB hasta el límite de memoria. Se midió con dictados de 10 s y con el micrófono cambiado por un WAV. La grabación más larga, de 5 minutos, suma unos 58 MB de audio (ADR 0013), más lo que ocupe convertirlo.
- `dicta-cli` suma `parquet` y `claxon`. La app no los incluye.
- Las diferencias de escritura cuentan como error aunque la palabra sea la misma, como `okey` y `ok`.
- Con el modelo preciso, un dictado de 10 s tarda unos 0.3 s más que antes. RNF-01 solo aplica al rápido, que no cambia.
- Un archivo del modelo preciso con otro nombre, pasado con `--model`, usa greedy.
- El margen sobre la meta es de un punto. Un cambio de modelo, de whisper.cpp o de sus parámetros obliga a medir otra vez.
- El modelo rápido no se mide como criterio: RNF-02 solo aplica al preciso.
