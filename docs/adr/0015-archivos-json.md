# 0015. Ajustes e historial en archivos JSON con versión

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RF-07, RF-09, RNF-03

## Contexto

La especificación guarda los ajustes y el historial en archivos JSON en la carpeta de datos de la app, pero no fija:

- El formato de los archivos.
- Cómo cambiarlo en versiones futuras.
- Qué hacer si un archivo está dañado, por ejemplo después de editarlo a mano o de un corte de luz a mitad de una escritura.

SPEC 02 anotaba la opción de poner `derive` de serde en los modelos del núcleo, pero `dicta-core` no tiene dependencias.

## Decisión

- Los DTOs con serde viven en `crates/dicta-adapters/src/storage.rs` y convierten desde y hacia los modelos de `dicta-core`. Los modelos del núcleo no llevan serde.
- `{data_dir}/settings.json`:

  ```json
  {
    "version": 1,
    "hotkey": "Ctrl+Alt+Space",
    "mode": "hold",
    "microphone": null,
    "model": "fast",
    "dictionary": [{ "from": "punto y aparte", "to": "\n" }]
  }
  ```

  - `mode` es `"hold"` o `"toggle"`, y `model` es `"fast"` o `"accurate"`.
  - Un campo que falta toma su valor de `Settings::default()`. Los campos desconocidos se ignoran.
- `{data_dir}/history.json` guarda la entrada más reciente primero y como máximo 20 entradas, solo con el texto y la fecha (RNF-03):

  ```json
  { "version": 1, "entries": [{ "text": "Hola, mundo.", "createdAt": 1797379200000 }] }
  ```

  `createdAt` son milisegundos desde el 1 de enero de 1970 (UTC).
- Si el archivo no existe, se usan los ajustes por defecto o un historial vacío.
- Un archivo está dañado si su JSON es inválido, si tiene valores inválidos o si su `version` no es 1. Se renombra a `settings.json.danado` o `history.json.danado`, sobrescribiendo uno anterior, y la app sigue con los valores por defecto o con el historial vacío.
- Cada escritura va primero a `{archivo}.tmp` y después se renombra sobre el archivo. `save` y `append` crean la carpeta de datos si no existe.

Se descartan:

- `derive` de serde en los modelos del núcleo. `dicta-core` dejaría de estar libre de dependencias y su forma quedaría atada al formato del archivo.
- Fallar sin arrancar la sesión si un archivo está dañado. Un error en un archivo de texto dejaría la app inútil.
- Sobrescribir el archivo dañado en silencio. Se perderían los ajustes sin dejar rastro.
- Fechas en texto ISO 8601. Necesitarían un crate de fechas; los milisegundos se convierten en JavaScript con `new Date(ms)`.

## Consecuencias

- Un cambio de formato sube `version` y agrega su conversión. Hasta entonces, un archivo con otra versión se aparta como dañado.
- El archivo `.danado` queda para revisarlo a mano. Solo se guarda el último.
- El sufijo `.danado` lo eligió la persona. Es un nombre de archivo que ve el usuario, no un identificador de código.
- El historial se reescribe completo en cada dictado. Con 20 entradas son unos pocos KB.
