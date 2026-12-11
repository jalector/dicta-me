# 0003. Versiones fijas de Rust, Node y pnpm

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-06

## Contexto

La sección 7 de la especificación pide usar las versiones estables más recientes de cada herramienta y fijarlas. `Cargo.lock` y `pnpm-lock.yaml` fijan las dependencias, pero no las herramientas que las compilan. Si la CI usa el canal `stable` sin fijar, una versión nueva de Rust puede traer reglas nuevas de clippy y romper la CI sin cambios en el código. Lo mismo pasa con Node y pnpm. Además, la PC de desarrollo y los runners de la CI podrían compilar con versiones distintas.

## Decisión

Cada herramienta tiene una versión exacta, nunca un rango ni un canal:

- Rust: `rust-toolchain.toml` con `channel = "1.100.1"` y los componentes `rustfmt` y `clippy`. rustup instala esa versión al compilar dentro del repositorio.
- Node: `.node-version` con `24.24.0`, la versión LTS más reciente de Node 24 al crear el repositorio. La CI la lee con `actions/setup-node`.
- pnpm: campo `packageManager` de `apps/desktop/package.json` con la versión exacta. Corepack en la PC y `pnpm/action-setup` en la CI la respetan.

## Consecuencias

- La PC de desarrollo y la CI compilan con las mismas versiones.
- Subir de versión es un pull request explícito que cambia uno de estos archivos y pasa por la CI.
- Las versiones no se actualizan solas. Alguien tiene que revisarlas de vez en cuando, porque Dependabot y Renovate quedan fuera del alcance de M1.
- En la PC hay que tener instalado Node 24. Si la versión local no coincide con `.node-version`, la CI sigue siendo la referencia.
