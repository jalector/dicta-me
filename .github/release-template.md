Dictado por voz para Windows, en español. Mantienes un atajo, hablas y el texto se pega donde está el cursor, en cualquier programa. Tu voz se procesa en tu computadora: el audio nunca se guarda ni sale de ella.

## Qué necesitas

- Windows 10 u 11 de 64 bits.
- Un procesador con AVX2. Lo tienen los Intel Core desde 2013 y los AMD Ryzen.
- Un micrófono.
- Internet la primera vez, para bajar el modelo de voz (unos 60 MB). Después funciona sin conexión.

## Instalar

1. Descarga `{{INSTALADOR}}`, en la lista **Assets** de esta página.
2. Abre el archivo. Windows muestra «Windows protegió su PC» porque el instalador no está firmado. Pulsa **Más información** y después **Ejecutar de todas formas**.
3. Sigue los pasos del instalador. No pide permisos de administrador.
4. Abre dicta-me. La primera vez te guía para bajar el modelo, probar el micrófono y hacer un dictado.

Para dictar, mantén **Ctrl+Alt+Espacio**, habla y suelta. El icono de dicta-me queda junto al reloj, y ahí se cambian los ajustes.

Si Windows bloquea la app sin mostrar la opción de abrirla, tu equipo tiene activado el **Control inteligente de aplicaciones**, que no acepta instaladores sin firma.

## Comprobar la descarga

SHA-256 de `{{INSTALADOR}}`:

```
{{SHA256}}
```

En PowerShell, desde la carpeta de la descarga: `Get-FileHash {{INSTALADOR}}`.
