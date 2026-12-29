# 0031. Inicio con Windows

- Estado: Aceptada
- Fecha: 2026-12-28
- Requerimientos: RF-07

## Contexto

dicta-me vive en la bandeja y solo sirve si está abierta. Hasta ahora había que abrirla a mano después de cada reinicio, y la especificación no decía nada de iniciarla con Windows.

Windows guarda esa lista en el registro de cada persona. También la muestra en «Aplicaciones de arranque», en el Administrador de tareas, y ahí se puede apagar una app sin que ella se entere.

## Decisión

Ajustes → General suma el grupo `Inicio` con la casilla `Abrir dicta-me al iniciar Windows`, apagada por defecto.

**Windows es la única fuente de verdad.** El valor no se guarda en `settings.json`. Con dos copias, apagarla en el Administrador de tareas dejaría la casilla encendida.

**Comandos** (`apps/desktop/src-tauri/src/autostart.rs`), con `tauri-plugin-autostart` 2.7:

- `get_autostart` lee el valor de Windows.
- `set_autostart` lo cambia y lo vuelve a leer. Si Windows no aplicó el cambio, devuelve un error aunque no haya dado ninguno.
- Corren fuera del hilo principal. El detalle de un error sale en stderr (ADR 0023).
- No reinician la sesión de dictado: no es un ajuste de la sesión (ADR 0022).
- La interfaz usa estos comandos y no los del plugin, que siguen sin permiso en `capabilities/default.json`.

**Casilla** (`apps/desktop/src/viewmodels/useAutostart.ts`):

- Lee el valor al abrir la pestaña, después de cada cambio y cuando la ventana recupera el foco.
- Si el cambio falla, vuelve al valor de Windows y dice `No se pudo cambiar el inicio con Windows`.
- Queda desactivada mientras no se haya podido leer el valor. Mostrarla apagada podría ser falso.

**Al iniciar con Windows** la app sigue el mismo arranque de siempre: queda en la bandeja sin abrir ninguna ventana. Si falta el modelo o el atajo está ocupado, abre la ventana que corresponde (ADR 0020 y ADR 0025).

Se descartan:

- Guardar el valor en `settings.json` y aplicarlo en cada arranque. Volvería a activar lo que la persona apagó en Windows.
- Activarla por defecto. Una app que se instala en el arranque sin preguntar da desconfianza.
- La versión 3.0 del plugin, que todavía es alpha.

## Consecuencias

- `dicta-core` y el formato de `settings.json` no cambian.
- La entrada se llama `dicta-me`, el `productName` de `tauri.conf.json`. El desinstalador de Tauri borra la entrada con ese nombre. Cambiar uno sin el otro la dejaría huérfana.
- La entrada apunta al ejecutable que activó la casilla. Activarla desde `tauri dev` registra el de desarrollo.
- Si la app se abre como administrador, el plugin escribe la entrada para todas las personas del equipo. Sin permisos de administrador ya no se puede quitar, y la casilla muestra el error. El plugin no permite cambiarlo, y dicta-me no necesita esos permisos.
- `tauri-plugin-autostart` se suma a los wrappers de `tauri` en `deny.toml`.
- Los dos comandos se prueban a mano, porque cambian el registro de quien los corre. Vitest prueba la casilla con respuestas simuladas.
