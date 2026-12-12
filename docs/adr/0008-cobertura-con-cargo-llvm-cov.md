# 0008. Cobertura del núcleo con cargo-llvm-cov

- Estado: Aceptada
- Fecha: 2026-12-11
- Requerimientos: RNF-09

## Contexto

RNF-09 pide una cobertura de pruebas de 70 % o más en `dicta-core`, y M2 termina cuando el núcleo la alcanza (sección 9 de la especificación). La especificación no dice con qué herramienta se mide ni dónde se exige. Sin una medida automática en la CI, la cobertura puede bajar sin que nadie lo note.

La herramienta tiene que funcionar en los dos sistemas de la CI (RNF-06): Windows con el toolchain MSVC y macOS, y con Rust estable, porque `rust-toolchain.toml` fija una versión estable (ADR 0003).

## Decisión

- La cobertura se mide con cargo-llvm-cov `0.9.4`, fijada en la CI (`taiki-e/install-action` con `tool: cargo-llvm-cov@0.9.4`) y en los prerrequisitos del `README.md`.
- `rust-toolchain.toml` suma el componente `llvm-tools-preview`. La PC y la CI lo instalan igual con `rustup toolchain install`.
- El comando es `cargo llvm-cov -p dicta-core --fail-under-lines 70`. El umbral es de 70 % de líneas, como dice RNF-09.
- Corre en los dos jobs de la matriz, después de "Pruebas de Rust", en el paso "Cobertura de dicta-core (70 % de líneas)". Los checks siguen llamándose `ci (windows-latest)` y `ci (macos-latest)`, así que la protección de `master` (ADR 0006) no cambia.
- Todas las pruebas del núcleo viven en `crates/dicta-core/tests/`, y `crates/dicta-core/src/` no lleva `#[cfg(test)]`. cargo-llvm-cov excluye `tests/` del reporte, pero sí cuenta los módulos `#[cfg(test)]` de `src/`. Así el 70 % mide solo código de producción.

Se descartan:

- cargo-tarpaulin. Está pensado para Linux, y en Windows y macOS su soporte es parcial.
- Medir solo en `windows-latest`. Ahorra poco tiempo y rompe la simetría de la CI.
- Un umbral por regiones. Es más estricto de lo que pide la especificación.
- `#[coverage(off)]` para excluir las pruebas de `src/`. Solo existe en nightly.
- Subir los reportes a servicios externos como Codecov o Coveralls. No hacen falta para exigir el umbral.

## Consecuencias

- Un pull request que baje la cobertura de `dicta-core` del 70 % deja la CI en rojo en Windows y macOS, y la protección de `master` impide el merge.
- La CI compila el núcleo una vez más con instrumentación, así que cada corrida tarda un poco más.
- Las pruebas del núcleo solo usan su API pública, porque viven fuera de `src/`. Lo que no se puede probar desde fuera tiene que exponerse o probarse a través de la API.
- `dicta-adapters` y `dicta-desktop` no se miden. Sumarlos es un cambio explícito en la CI.
- Subir la versión de cargo-llvm-cov es un pull request explícito que cambia la CI y el `README.md`, porque una versión nueva puede medir distinto.
