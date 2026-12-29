# Pruebas manuales

Tres comprobaciones que una persona hace con su voz y su micrófono. Junto con las pruebas de extremo a extremo (ADR 0026), cubren los tres criterios de «El MVP está terminado cuando» (sección 2 de la [especificación](especificacion.md), ADR 0028 y ADR 0032). Se repiten antes de publicar una versión.

## Antes de empezar

Estos pasos son para las pruebas 1 y 2. La 3 usa el instalador.

1. Cierra dicta-me desde su icono en la bandeja, con **Salir**.
2. Compila la versión normal. `e2e:build` deja la copia de prueba en la misma ruta, y esa copia ignora el micrófono:

   ```bash
   pnpm --dir apps/desktop build
   pnpm --dir apps/desktop tauri build --no-bundle
   ```

3. Abre `target/release/dicta-desktop.exe`.
4. En **Ajustes → Modelo**, elige el preciso. En **Ajustes → General**, mira cuál es tu atajo y si se mantiene o se pulsa.

## 1. Bloc de notas (RF-01, RF-03, RF-04)

1. Abre el Bloc de notas y haz clic en el área de texto.
2. Dicta esta frase, de unos 10 segundos, con voz normal:

   > Buenos días, te escribo para confirmar la reunión del jueves a las diez de la mañana en la oficina de siempre. Avísame si necesitas que lleve algo más.

**Pasa si** el texto aparece en el cursor y tiene como máximo una palabra distinta. Las mayúsculas, los signos y los números en cifras no cuentan como diferencia.

## 2. Sin internet (RNF-04)

1. Cierra dicta-me desde la bandeja.
2. Apaga el Wi-Fi y, si lo hay, desconecta el cable de red. Comprueba que el navegador no abre ninguna página.
3. Abre dicta-me otra vez.
4. Dicta una frase en el Bloc de notas.
5. En **Ajustes → General**, cambia el modo del atajo y dicta otra vez.
6. En **Ajustes → Historial**, copia un texto y pégalo en el Bloc de notas.
7. Vuelve a conectar la red y deja el modo como estaba.

**Pasa si** todo funciona y no aparece ningún error.

## 3. Instalar en un Windows limpio (RNF-07)

Se hace en Windows Sandbox, un Windows limpio que se borra al cerrarlo. La primera vez hay que activarlo, en PowerShell como administrador, y reiniciar:

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName "Containers-DisposableClientVM" -All
```

1. Cierra dicta-me en tu PC. Así el atajo llega a Windows Sandbox.
2. Abre **Windows Sandbox** desde el menú Inicio.
3. Dentro, abre Edge y descarga el instalador de la página de la versión. Un borrador no se ve sin iniciar sesión: en ese caso descárgalo en tu PC, cópialo y pégalo en el escritorio de Windows Sandbox.
4. Empieza a contar el tiempo y abre el instalador. En el aviso de Windows, pulsa **Más información** y después **Ejecutar de todas formas**.
5. Termina la instalación y abre dicta-me.
6. Elige el modelo rápido y sigue los tres pasos del primer arranque.
7. Detén el reloj cuando aparezca el texto del primer dictado, en el paso 3.

**Pasa si** son menos de 3 minutos, no pidió permisos de administrador y no hizo falta instalar nada más a mano.

Si falta WebView2, el instalador lo descarga solo. Ese tiempo cuenta.

## Resultados

| Fecha | Prueba | Windows | Modelo | Resultado |
| --- | --- | --- | --- | --- |
| 2026-12-28 | Bloc de notas | 11 Pro 26H2 (26300.10251) | Preciso | Pasa: ninguna palabra distinta |
| 2026-12-28 | Bloc de notas | 11 Pro 26H2 (26300.10251) | Rápido | No pasa: 1 de 4 intentos dentro del límite. Los otros tuvieron 5, 9 y 25 palabras distintas, sin contar un «punto» dictado en voz alta |
| 2026-12-28 | Sin internet | 11 Pro 26H2 (26300.10251) | Sin anotar | Pasa |
