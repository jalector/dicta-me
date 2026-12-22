# 0018. Nivel de audio para la onda de la píldora

- Estado: Aceptada
- Fecha: 2026-12-20
- Requerimientos: RF-05, RNF-03

## Contexto

La píldora muestra "Escuchando" con una onda de audio (sección 5 de la especificación), y la superficie "Píldora flotante" muestra el "nivel de audio". Ningún puerto del núcleo lo entrega:

- `AudioSource::stop` devuelve todo el audio al final de la grabación, y `start` no devuelve nada (sección 6.4).
- `SessionEvent` solo lleva cambios de estado y entradas del historial (ADR 0017).

La especificación tampoco dice cada cuánto se mide el nivel ni en qué escala. SPEC 06 necesitará el mismo dato para el medidor de volumen de la prueba de micrófono.

## Decisión

- El nivel sale por un callback opcional del adaptador de micrófono. `CpalAudioSource::with_level(on_level)` lo agrega. `CpalAudioSource::new` no cambia, y sin `with_level` el adaptador no mide nada.
- `LevelCallback` es `Arc<dyn Fn(f32) + Send + Sync>`. Recibe un nivel de 0.0 a 1.0.
- `LevelMeter` agrupa las muestras mono en ventanas de 50 ms a la frecuencia del micrófono, antes de remuestrear. Así da 20 niveles por segundo (`LEVELS_PER_SECOND`), sin importar el tamaño de los bloques que entrega cpal.
- `level_from_rms` pasa el RMS de cada ventana a decibelios y lo lleva de forma lineal al rango de 0.0 a 1.0:
  - `LEVEL_FLOOR_DB` (-55 dB) o menos da 0.0.
  - `LEVEL_CEILING_DB` (-15 dB) o más da 1.0.
  - Un RMS de cero, o que no es un número, da 0.0.
- El callback de cpal guarda las muestras, suelta su candado y después llama a `on_level`. Un callback lento no retrasa a `stop`.
- Solo hay niveles entre `start` y `stop`, porque el micrófono está cerrado el resto del tiempo (ADR 0013).
- Del adaptador solo sale el nivel, que es un número. El audio nunca sale del adaptador (RNF-03).

Se descartan:

- Llevar el nivel por `AudioSource` y `SessionEvent`. Cambiaría una firma de la sección 6.4, los falsos de prueba y la CLI por un dato que solo dibuja la interfaz.
- Una onda decorativa que no depende del micrófono. No avisaría de un micrófono mudo.
- Un parámetro nuevo en `CpalAudioSource::new`. La CLI y las pruebas tendrían que cambiar sin usarlo.
- Medir el nivel después de remuestrear a 16 kHz. `stop` remuestrea todo al final, así que el nivel llegaría tarde.

## Consecuencias

- `dicta-core` no cambia. La raíz de composición de `src-tauri` conecta `with_level` con el evento `audio:level`, y SPEC 06 lo reutiliza en la prueba de micrófono.
- `on_level` corre en el hilo de audio de cpal: tiene que volver rápido. Emitir un evento de Tauri solo lo encola.
- La CLI no llama a `with_level`, así que la puerta de latencia (RNF-01) mide lo mismo que antes. El workflow `latency` lo comprueba en cada PR.
- Los límites de -55 y -15 dB son dos constantes. Si la onda queda plana o saturada con un micrófono, se ajustan ahí.
- `level_from_rms` y `LevelMeter` son puros y se prueban sin micrófono. El nivel real se prueba con `--ignored`.
