# 0007. Dos convenciones de nombres de ramas: `spec-NN-slug` y `tipo/id-descripcion`

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

`CLAUDE.md` pedía nombrar todas las ramas como `tipo/id-descripcion`, por ejemplo `feat/rf-04-pegado-cursor`. El comando `/spec-impl`, que implementa los specs de `specs/`, crea la rama `spec-NN-slug` a partir del nombre del archivo del spec, por ejemplo `spec-01-repositorio-y-ci`.

El historial del repositorio ya usa las dos formas: los pull requests #1 y #2 salieron de `spec-01-repositorio-y-ci`, y el #3, que solo marcó el spec 01 como implementado, salió de `docs/rnf-06-spec-01-implementado`. La regla de `CLAUDE.md` no describía lo que el proyecto hace de verdad.

## Decisión

Las dos convenciones conviven, cada una para su caso:

- `spec-NN-slug` para implementar un spec de `specs/`. La crea `/spec-impl` con el nombre del archivo del spec sin la extensión, por ejemplo `spec-02-nucleo`.
- `tipo/id-descripcion` para cualquier cambio fuera de un spec, por ejemplo `docs/rnf-06-spec-01-implementado` o `fix/rf-04-pegado-cursor`.

`CLAUDE.md` describe las dos y cuándo se usa cada una.

Se descartan:

- Usar solo `tipo/id-descripcion` con `AutoCreateBranch: false` en `specs/.spec-config.yml`. Obliga a crear la rama a mano antes de cada `/spec-impl`.
- Usar solo `spec-NN-slug`. Los cambios sin spec se quedarían sin convención.

## Consecuencias

- La regla de `CLAUDE.md` coincide con el historial del repositorio y con lo que hace `/spec-impl`.
- Por el nombre de la rama se sabe si un pull request implementa un spec completo o es un cambio suelto.
- Las ramas `spec-NN-slug` no llevan los IDs de requerimientos en el nombre. Los IDs van en el spec, en los commits y en el pull request.
- Cambiar el nombre que crea `/spec-impl` exige un ADR nuevo que sustituya a este.
