# 0011. La grabación se corta a los 5 minutos

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RF-10

## Contexto

En modo alternar (RF-10), una pulsación empieza a grabar y la siguiente termina. Si el usuario olvida la segunda pulsación, la grabación no termina nunca: el audio crece en memoria sin límite y, cuando por fin se transcribe, tarda minutos. En modo mantener pasa lo mismo si se pierde el evento de soltar el atajo. La especificación no fija una duración máxima.

## Decisión

`DictationSession` corta la grabación al llegar a `SessionConfig::max_recording`, en ambos modos. El valor por defecto es de 5 minutos.

- Al empezar a grabar, el hilo de control calcula el momento del corte. Mientras graba, espera con `recv_timeout` solo el tiempo que le queda.
- Al vencer el plazo, aplica la entrada `RecordingLimitReached`: detiene el micrófono y transcribe lo grabado, igual que al soltar el atajo. El dictado no se pierde.
- `SessionConfig` se pasa a `DictationSession::start` desde la raíz de composición. Las pruebas usan 50 ms para no esperar 5 minutos.
- El diagrama 6.2 de la especificación muestra el corte en la transición `Grabando → Transcribiendo`.

Se descartan:

- Grabar sin límite. Un dictado olvidado en modo alternar crece sin fin y tardaría minutos en transcribirse.
- Cortar a los 2 minutos. Cortaría dictados largos.
- Descartar el audio al llegar al límite. El usuario perdería lo que dictó.

## Consecuencias

- Un dictado dura como mucho 5 minutos: unos 19 MB de audio PCM f32 a 16 kHz en memoria.
- Un dictado que pasa de 5 minutos se transcribe hasta ese punto, y el resto no se graba. El usuario puede seguir con otro dictado.
- En modo mantener, si el usuario suelta el atajo después del corte, el evento llega en otro estado y se ignora.
- El límite no es un ajuste del usuario. Si hace falta cambiarlo, la raíz de composición pasa otro `SessionConfig`, y exponerlo en la interfaz sería un cambio de la especificación.
