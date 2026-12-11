# 0002. Licencia MIT

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

El repositorio es público y no tenía licencia. Sin licencia, nadie puede usar, copiar ni modificar el código legalmente, aunque esté visible. Las piezas principales del stack son de código abierto: whisper.cpp usa MIT y Tauri usa MIT o Apache-2.0.

## Decisión

El código de dicta-me se publica con licencia MIT. El texto completo está en `LICENSE`, con año 2026 y como titular la persona dueña del repositorio. La sección 7 de la especificación lo menciona.

Se descartan la doble licencia MIT o Apache-2.0 y publicar sin licencia.

## Consecuencias

- Cualquiera puede usar, modificar y redistribuir el código si conserva el aviso de copyright.
- El workspace de Cargo declara `license = "MIT"` en `[workspace.package]`.
- Las dependencias deben tener licencias compatibles con distribuir bajo MIT. `deny.toml` lo comprueba (ADR 0004).
