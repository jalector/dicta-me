# 0009. La lógica del diccionario personal vive en el núcleo (M2)

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RF-11

## Contexto

RF-11 pide un diccionario personal: una lista de reemplazos que se aplica al texto antes de pegarlo, y cuyos términos se pasan a Whisper como prompt inicial. La tabla de la sección 9 de la especificación ponía todo el diccionario en M4 (Interfaz).

Aplicar los reemplazos y armar el prompt inicial es lógica de dominio: decide qué texto se pega y qué recibe el motor de voz. `DictationSession`, que se construye en M2, es quien llama al `Transcriber` y al `TextInserter`. Si el diccionario llega en M4, la sesión tendría que cambiar otra vez en M4, y esa lógica quedaría sin probar hasta entonces.

La especificación tampoco dice cómo se busca cada frase: sin distinguir mayúsculas o con el texto exacto, como palabra completa o en cualquier parte, con o sin expresiones regulares.

## Decisión

La lógica del diccionario pasa a M2, en `crates/dicta-core/src/dictionary.rs`, con dos funciones:

- `apply(text, dictionary)`: busca cada `from` sin distinguir mayúsculas y solo como palabra o frase completa: el carácter anterior y el siguiente no son letras ni números. Aplica los reemplazos en el orden de la lista, cada uno a todas sus apariciones, y pone `to` tal cual. Ignora las entradas con `from` vacío. Compara carácter por carácter sobre el texto original, sin expresiones regulares.
- `initial_prompt(dictionary)`: une con `", "` los `to` que tienen al menos una letra, sin repetir y en el orden de la lista. Devuelve `None` si no queda ningún término.

`DictationSession` pasa el prompt al `Transcriber` y aplica los reemplazos antes de guardar en el historial y pegar. M4 conserva solo la pestaña del diccionario en la interfaz. La tabla de la sección 9 lo refleja: M2 suma "lógica del diccionario personal" y "RF-11 (lógica)", y M4 dice "pestaña del diccionario personal".

Se descartan:

- Dejar toda la lógica en M4. La sesión tendría que cambiar otra vez en M4.
- Buscar el texto exacto. "Punto y aparte" al inicio de una frase no coincidiría con "punto y aparte".
- Expresiones regulares. Agregan el crate `regex` al núcleo y son difíciles de escribir para alguien sin conocimientos técnicos.
- Pasar todo el texto a minúsculas antes de buscar. Algunos caracteres cambian de longitud en bytes al pasar a minúsculas, y los índices quedarían desplazados.

## Consecuencias

- El diccionario se prueba desde M2 con pruebas unitarias y dentro de la sesión con adaptadores falsos, y cuenta para la cobertura de RNF-09.
- `dicta-core` sigue sin dependencias.
- Los reemplazos como `"\n"` no entran en el prompt inicial, porque no son términos.
- Un reemplazo puede dejar puntuación suelta, por ejemplo `"Hola, \n."` con "punto y aparte". Se acepta en M2 y se ajusta en M4 con dictados reales.
- M4 todavía tiene que editar el diccionario en la interfaz y guardarlo en los ajustes. Cambiar los ajustes con la sesión en marcha también queda para M4.
