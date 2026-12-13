# 0014. Portapapeles con arboard en dicta-adapters

- Estado: Aceptada
- Fecha: 2026-12-12
- Requerimientos: RF-04, RNF-01, RNF-08

## Contexto

La especificación ponía el portapapeles en el plugin de portapapeles de Tauri, dentro de `apps/desktop/src-tauri` (sección 7 y `CLAUDE.md`). Pero la CLI `dicta-cli` de M3 tiene que pegar para medir la latencia completa (RNF-01), y el plugin solo corre dentro de una app de Tauri.

Además, RF-04 pide restaurar lo que había en el portapapeles después de pegar, y la especificación no dice:

- Qué formatos restaurar.
- Cuánto esperar antes de restaurar.
- Qué hacer si falla cada paso.

## Decisión

- El portapapeles vive en `dicta-adapters` con arboard, la misma librería que usa por dentro el plugin de portapapeles de Tauri. La app y la CLI usan el mismo adaptador.
- `deny.toml` prohíbe `arboard` fuera de `dicta-adapters`. arboard se suma a los crates de plataforma que `dicta-core` no puede usar.
- `ClipboardInserter` sigue este orden:
  1. Lee lo que hay en el portapapeles: texto, imagen o nada.
  2. Escribe el texto dictado. Si falla, devuelve `CoreError::Insertion`.
  3. Envía Ctrl+V con enigo (Cmd+V en macOS). En Windows usa la tecla virtual V, que funciona con cualquier distribución de teclado. Si falla, devuelve `CoreError::Insertion` y no restaura: el texto queda en el portapapeles (RNF-08).
  4. Espera 250 ms (`RESTORE_DELAY`), para que la app de destino alcance a leer el portapapeles.
  5. Restaura lo que había. Si no había texto ni imagen, vacía el portapapeles. Si restaurar falla, `insert` devuelve `Ok`, porque el texto ya se pegó.
- Los traits internos `ClipboardBackend` y `PasteKeys` permiten probar ese orden en la CI sin escritorio.
- `ArboardClipboard` y `EnigoKeys` crean su `arboard::Clipboard` y su `enigo::Enigo` en cada llamada, así los dos son `Send`.
- El texto dictado se copia de forma normal. Si la persona tiene activo el historial del portapapeles de Windows (Win+V), aparece ahí.

Se descartan:

- El plugin de portapapeles de Tauri. Obligaría a una CLI que no pega o a una CLI que arranca Tauri.
- Restaurar solo texto. Una imagen copiada se perdería al dictar.
- Restaurar todos los formatos con la API de Win32. Es código solo de Windows.
- Excluir el texto dictado de Win+V y de la nube del portapapeles.

## Consecuencias

- La espera de 250 ms cuenta en la latencia de cada dictado.
- Se pierden los formatos que no son texto ni imagen, como archivos copiados o texto con formato. Se restaura su versión de texto si la hay.
- En apps lentas (por ejemplo, las de Electron) 250 ms podrían no alcanzar, y pegarían el contenido anterior. La espera es una constante, y cambiarla es un PR propio.
- La sección 7 de la especificación, el diagrama 6.1 y `CLAUDE.md` nombran arboard.
