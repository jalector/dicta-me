# 0005. Identificador de la app: `io.github.jalector.dictame`

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

Tauri pide un identificador único en notación de dominio inverso (`identifier` en `tauri.conf.json`). Define la carpeta de datos de la app (`%APPDATA%\<identificador>` en Windows y `~/Library/Application Support/<identificador>` en macOS) y el identificador del bundle en macOS. Ahí vivirán los modelos, los ajustes y el historial a partir de M3. Cambiarlo después de publicar la app separa los datos de quien ya la instaló.

El identificador debe basarse en un dominio que la persona dueña del proyecto controle. Además, en macOS no debe terminar en `.app`, porque choca con la extensión de los bundles.

## Decisión

El identificador es `io.github.jalector.dictame`. Se basa en `jalector.github.io`, el dominio de GitHub Pages de la cuenta dueña del repositorio. El nombre visible de la app (`productName`) y el título de la ventana son `dicta-me`.

Se descarta `com.dictame.desktop`, porque el dominio `dictame.com` no es de la persona.

## Consecuencias

- La carpeta de datos en Windows es `%APPDATA%\io.github.jalector.dictame`.
- Si el repositorio cambia de cuenta, el identificador se mantiene: cambiarlo movería la carpeta de datos de los usuarios. Cambiarlo exige un ADR nuevo y un plan para migrar los datos.
