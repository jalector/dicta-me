# 0001. La rama principal es `master`

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

El repositorio se creó con `master` como rama principal. La sección 8 de `docs/especificacion.md` y `CLAUDE.md` hablaban de `main`. Esa diferencia confunde a quien abre pull requests y configura la protección de la rama: las instrucciones apuntan a una rama que no existe.

## Decisión

La rama principal es `master`. Se corrigen la sección 8 de la especificación y `CLAUDE.md` para que digan `master`. La rama no se renombra a `main`.

## Consecuencias

- La documentación, la CI (`push` hacia `master`) y la protección de la rama usan el mismo nombre.
- No hace falta tocar la configuración de GitHub ni los clones existentes.
- Renombrar la rama en el futuro exige un ADR nuevo que sustituya a este y actualizar la CI y la protección de la rama en el mismo cambio.
