# Audio fijo de las pruebas

## `quijote-10s.wav`

10 s de una lectura en español del capítulo 1 de *Don Quijote de la Mancha*, desde "En un lugar de la Mancha". Lo usan la prueba `rf03_transcribes_spanish_fixture` y la puerta de latencia de `dicta-cli bench` (ADR 0016).

| Dato | Valor |
| --- | --- |
| Libro | *El ingenioso hidalgo Don Quijote de la Mancha*, de Miguel de Cervantes Saavedra |
| Sección | 001, Primera parte, capítulo I |
| Lector | Lu (LibriVox) |
| Página de LibriVox | https://librivox.org/el-ingenioso-hidalgo-by-miguel-de-cervantes-saavedra/ |
| Archivo de origen | https://archive.org/download/donquijote_2507_librivox/donquijote_001_cervantes_64kb.mp3 |
| Segundo de inicio | 26.5 s del archivo de origen |
| Formato | WAV PCM de 16 bits, 16 kHz, mono, 10 s (320 044 bytes) |
| Licencia | Dominio público (LibriVox, Public Domain Mark 1.0) |

Texto esperado, aproximado (el corte termina a mitad de la frase):

> En un lugar de la Mancha, de cuyo nombre no quiero acordarme, no ha mucho tiempo que vivía un hidalgo de los de lanza en astillero…

Las pruebas solo exigen que el texto transcrito contenga "en un lugar de la mancha", sin distinguir mayúsculas ni signos.

Se eligió esta grabación y no la de *Don Quijote, Volume 1* (`don_quijote_vol1_0706_librivox`) porque, en esa, el modelo rápido transcribe "En el lugar de la Mancha".

## Cómo se generó

```bash
curl -L -o donquijote_001.mp3 https://archive.org/download/donquijote_2507_librivox/donquijote_001_cervantes_64kb.mp3
ffmpeg -ss 26.5 -t 10 -i donquijote_001.mp3 -ar 16000 -ac 1 -c:a pcm_s16le -map_metadata -1 -fflags +bitexact quijote-10s.wav
```

El audio de los dictados nunca se guarda en disco (RNF-03). Este archivo es una grabación de prueba de dominio público, no un dictado.
