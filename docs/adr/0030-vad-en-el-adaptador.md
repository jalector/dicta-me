# 0030. VAD en el adaptador

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RF-03, RNF-01, RNF-02

## Contexto

El ADR 0013 eligió el VAD Silero de whisper.cpp para quitar los silencios antes de transcribir. Estaba configurado, pero nunca se ejecutó (ADR 0027): whisper-rs 0.16 llama a `whisper_full_with_state`, y whisper.cpp solo aplica el VAD en `whisper_full`.

Sin VAD, Whisper inventa texto cuando nadie habla. Con 10 s de ruido bajo, el modelo rápido escribe «y».

## Decisión

El adaptador ejecuta el VAD por su cuenta, en `crates/dicta-adapters/src/whisper.rs`. Esto completa los ADR 0013 y 0027.

- `WhisperTranscriber` guarda un `WhisperVadContext`, que whisper-rs ya ofrece, detrás de un `Mutex`. Lo crea en `new` y lo reutiliza en cada dictado.
- `transcribe` busca los tramos con voz, los une con `keep_speech` y pasa ese audio a whisper.cpp.
- `keep_speech` une los tramos igual que `whisper_full`: alarga 0.1 s cada uno, menos el último, y pone 0.1 s de silencio entre dos.
- Los parámetros son los de whisper.cpp: umbral de 0.5, voz de 250 ms o más y 30 ms de margen.
- Si no hay voz, devuelve un texto vacío sin llamar al modelo. La sesión avisa `NoSpeech`.
- El VAD usa 1 hilo. Con 10 s de audio tarda 0.02 s, y con 4 hilos 0.07 s.

Se descartan:

- Llamar a `whisper_full` con `whisper-rs-sys`. Sería código `unsafe` propio.
- Un margen de 200 ms. Mejora el error en 0.11 puntos y suma 0.2 s con el modelo preciso (ADR 0027).
- Quitar el VAD. Un dictado en silencio seguiría escribiendo texto inventado.

## Consecuencias

**Precisión.** `dicta-cli wer` con el corpus completo, el modelo preciso y 8 hilos, el 2026-12-28:

| Medición | Error `Dictation` | Error `Strict` |
| --- | --- | --- |
| Sin VAD (ADR 0027) | 16.03 % (2 033 de 12 679) | 19.65 % (2 586 de 13 161) |
| **Con VAD y compilación portable** | **16.42 % (2 082)** | **20.01 % (2 634)** |

RNF-02 se cumple. El margen sobre el 17 % baja a 0.58 puntos.

**Latencia en la PC de desarrollo** (Ryzen 7 5800X). Mediana de 5 corridas de `dicta-cli bench --no-paste` con el audio fijo de 10 s, medidas el mismo día:

| Modelo | Hilos | Compilación anterior, sin VAD | Portable, con VAD |
| --- | --- | --- | --- |
| Rápido | 8 | 0.78 s | 0.80 s |
| Rápido | 4 | 1.21 s | 1.26 s |
| Preciso | 8 | 2.97 s | 3.00 s |
| Preciso | 4 | 4.98 s | 4.99 s |

RNF-01 solo aplica al modelo rápido, y se decide en el runner de la CI (ADR 0016). En M3 la mediana fue de 2.85 s. Con los dos cambios, `latency (windows-latest)` corrió tres veces en el PR #13, siempre con el mismo código de transcripción:

| Commit | Mediana | Corridas | Puerta de 3.00 s |
| --- | --- | --- | --- |
| `b9f6232` | 2.90 s | 2.89 a 2.95 s | Pasa |
| `e368602` | 3.36 s | 3.07 a 3.99 s | No pasa |
| `905ace3` | 2.36 s | 2.34 a 2.50 s | Pasa |

La puerta se cumple, porque no hubo dos fallos seguidos (ADR 0016). La diferencia no viene del VAD, que tardó entre 0.03 y 0.04 s por dictado en las tres. Con el mismo código, lo más probable es que venga del equipo que asigna GitHub, y puede volver a fallar por eso.

**Otras:**

- Una palabra suelta muy corta puede quedar sin texto. En el corpus pasó al menos con dos audios que solo dicen «sí». La persona ve «No se reconoció ninguna voz» y puede repetirla.
- El texto puede cambiar en alguna palabra, porque Whisper recibe un audio un poco distinto. En el audio fijo, el modelo rápido escribía «un idalgo» y ahora escribe «unidad algo». El preciso no cambia.
- Si falla la detección de voz, el dictado falla con el mismo aviso que un error de transcripción.
- `keep_speech` repite una parte de whisper.cpp. Si una versión nueva cambia cómo une los tramos, hay que revisarla. Si whisper-rs llega a llamar a `whisper_full`, se puede quitar.
- Un archivo del VAD que no se puede abrir falla al arrancar la app, y no en el primer dictado.
