# 0006. Protección de `master`: PR obligatorio, CI verde y 0 aprobaciones

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

`CLAUDE.md` pide trabajar en ramas y abrir pull requests, y que una persona apruebe cada merge a `master`. Sin protección, cualquiera con permisos de escritura, incluida la cuenta con la que trabaja Claude Code, puede hacer push directo a `master` y saltarse la CI.

Claude Code abre los pull requests con la cuenta de la persona dueña del repositorio, y GitHub no deja aprobar los propios pull requests. Si se exige 1 aprobación, ningún merge es posible con una sola cuenta.

## Decisión

La rama `master` de `jalector/dicta-me` tiene esta protección, aplicada con `gh api` sobre `repos/jalector/dicta-me/branches/master/protection`:

- Pull request obligatorio con 0 aprobaciones. El merge que hace la persona es la revisión humana.
- Revisiones de estado obligatorias, con estos nombres exactos:
  - `ci (windows-latest)`
  - `ci (macos-latest)`
- No exige que la rama esté al día con `master` antes del merge (`strict: false`).
- Aplica también a los administradores (`enforce_admins: true`).
- Sin force-push ni borrado de `master`.

Se descartan exigir 1 aprobación, porque bloquearía todos los merges con una sola cuenta, y dejar `master` sin protección.

## Consecuencias

- Todo cambio a `master` entra por un pull request con la CI en verde en Windows y macOS. Nadie, ni la persona administradora, puede hacer push directo.
- Los nombres de las revisiones dependen del job `ci` y de su matriz `os` en `.github/workflows/ci.yml`. Si se renombra el job o cambia la matriz, la protección esperaría revisiones que ya no existen y bloquearía todos los merges. Renombrarlos obliga a actualizar la protección en el mismo pull request.
- Si el proyecto suma una segunda cuenta que revise, se puede subir a 1 aprobación con un ADR nuevo que sustituya a este.
- Para consultar la configuración: `gh api repos/jalector/dicta-me/branches/master/protection`.
