# 0028. Criterios del MVP que cierra M5

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RF-04, RNF-02, RNF-04, RNF-05, RNF-07

## Contexto

La sección 9 de la especificación termina M5 cuando pasan los tres criterios de «El MVP está terminado cuando». Dos de ellos no encajan:

- Uno pide que una persona instale la app y haga su primer dictado en menos de 3 minutos. El instalador llega en M6, que ya tiene ese mismo criterio de terminado.
- Otro pide comprobar el dictado en Bloc de notas, Word, Chrome y Slack. Son cuatro pruebas a mano en cada versión, y las cuatro usan el mismo pegado: portapapeles y Ctrl+V (ADR 0014).

La especificación tampoco dice qué frase se dicta, cuándo se considera correcta ni dónde queda el resultado.

## Decisión

La persona eligió estos cambios en SPEC 07:

- **El criterio de las apps pide solo Bloc de notas.** Word, Chrome y Slack salen de la condición para terminar el MVP. dicta-me sigue siendo para cualquier app, como dice la sección 1.
- **El criterio de instalar en menos de 3 minutos queda en M6.** M5 termina con los otros dos, RNF-02 y RNF-05.
- **`docs/pruebas-manuales.md` tiene la lista manual:** Bloc de notas y uso sin internet. Lleva los pasos, la frase y una tabla con la fecha, la versión de Windows, el modelo y el resultado.
- **La frase se dicta con el modelo preciso,** el mismo con el que se mide la precisión (ADR 0027). SPEC 07 pedía el rápido, y el 2026-12-28 solo 1 de 4 intentos quedó dentro del límite. Con el preciso no hubo ninguna palabra distinta.
- **La frase es correcta con una palabra distinta como máximo.** Las mayúsculas, los signos y los números en cifras no cuentan. La precisión se mide aparte, con un corpus (ADR 0027).

Se descartan:

- Un instalador sin firmar para ensayar el criterio en M5. SmartScreen lo marcaría, y la prueba no se parecería a la real.
- Dejar Word, Chrome y Slack como pendientes de M6. Sería mover el mismo trabajo.
- Esperar a que pase con el modelo rápido. En una muestra de 40 audios del corpus se equivoca en 22.8 % de las palabras, contra 16.1 % del preciso. Con beam search baja solo a 21.7 %.
- Automatizar el Bloc de notas. Hay que controlar una ventana ajena (ADR 0026).

## Consecuencias

- El modelo por defecto es el rápido, así que una instalación nueva empieza con el que más se equivoca. Conviene revisar esa elección en otro spec antes de publicar en M6. El preciso pesa 190 MB, y en la PC de desarrollo tarda 2.85 s con 10 s de audio, cerca del límite de RNF-01.
- La app se publica sin una prueba registrada del pegado en Word, Chrome ni Slack. Si falla en alguna, el texto queda en el historial y en el portapapeles (RNF-08).
- La lista manual toma unos 5 minutos y se repite antes de cada versión.
- El MVP no está terminado al cerrar M5. Falta el criterio de M6.
