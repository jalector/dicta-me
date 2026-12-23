# 0021. Puntuación junto a los saltos de línea del diccionario

- Estado: Aceptada
- Fecha: 2026-12-23
- Requerimientos: RF-11

## Contexto

RF-11 pone como ejemplo el reemplazo "punto y aparte" → salto de línea. Whisper no sabe que la frase es una orden: la escribe como parte del texto y le pone puntuación alrededor, por ejemplo `Hola. Punto y aparte. Adiós`. Con el reemplazo tal cual, el resultado era `"Hola. \n. Adiós"`: un punto suelto al principio de la línea nueva.

El ADR 0009 aceptó ese resultado en M2 y dejó el ajuste para M4. SPEC 05 agrega la pestaña del diccionario, así que la persona ya puede crear ese reemplazo sin editar `settings.json`.

## Decisión

Este ADR completa el ADR 0009. La limpieza vive en `apply`, en `crates/dicta-core/src/dictionary.rs`:

- Solo aplica cuando `to` no está vacío y todos sus caracteres son `\n`. Los demás reemplazos se ponen tal cual, como hasta ahora.
- Antes de la frase se quitan los espacios y los signos `,` `;` `:`. Los signos `.` `?` `!` `…` se conservan.
- Después de la frase se quitan los espacios y los signos `.` `,` `;` `:` `…`.
- La limpieza nunca quita un `\n`, así que dos frases seguidas dan dos saltos.

| Texto de Whisper | Resultado |
| --- | --- |
| `Hola. Punto y aparte. Adiós` | `Hola.\nAdiós` |
| `Hola, punto y aparte, adiós` | `Hola\nadiós` |
| `¿Vienes? Punto y aparte. Avisa` | `¿Vienes?\nAvisa` |
| `Hola. Punto y aparte.` | `Hola.\n` |

El punto anterior se conserva porque cierra la frase. La coma se quita porque Whisper la puso al creer que la frase continuaba.

Se descartan:

- Limpiar en todo reemplazo sin letras ni números, como "coma" → `,`. Cubre más casos, pero puede borrar puntuación correcta.
- No tocar el núcleo y aceptar el punto suelto. El ejemplo de la especificación no serviría en la práctica.
- Poner un punto al final de la línea si falta. Cambiaría el texto que dictó la persona.

## Consecuencias

- El ejemplo de RF-11 funciona con la puntuación que pone Whisper.
- La palabra que sigue al salto conserva sus mayúsculas y minúsculas: `Hola, punto y aparte, adiós` deja `adiós` en minúscula.
- Los signos `¡` `!` `¿` `?` pegados a la frase no se quitan, como en `¡Punto y aparte!`. Es raro, y quitarlos puede dejar otra frase sin su signo.
- Un reemplazo que lleva un salto y algo más, como `.\n`, no limpia nada.
- Las reglas son dos listas de signos en `dictionary.rs`. Si los dictados reales piden otro signo, se agrega ahí.
- Las pruebas de M2 que aceptaban la puntuación suelta cambian su texto esperado.
