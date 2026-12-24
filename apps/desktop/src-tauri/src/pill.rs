//! Ventana de la píldora (RF-05): posición en pantalla y comando para mostrarla u
//! ocultarla. Ver ADR 0019.
//!
//! `tauri.conf.json` define la ventana: transparente, siempre encima, sin foco y sin
//! icono en la barra de tareas. Solo la interfaz decide cuándo se ve, con
//! `set_pill_visible`.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, WebviewWindow};

/// Etiqueta de la ventana en `tauri.conf.json`.
pub const PILL_LABEL: &str = "pill";
/// Separación entre la píldora y la barra de tareas, en px lógicos.
pub const PILL_MARGIN: f64 = 24.0;

/// Posición de la ventana: abajo al centro del área de trabajo, que no incluye la
/// barra de tareas, y `PILL_MARGIN` px lógicos por encima de su borde inferior.
pub fn pill_position(
    work_area: PhysicalRect<i32, u32>,
    window: PhysicalSize<u32>,
    scale: f64,
) -> PhysicalPosition<i32> {
    let free_width = i64::from(work_area.size.width) - i64::from(window.width);
    let x = i64::from(work_area.position.x) + free_width / 2;
    let margin = (PILL_MARGIN * scale).round() as i64;
    let y = i64::from(work_area.position.y) + i64::from(work_area.size.height)
        - i64::from(window.height)
        - margin;
    PhysicalPosition::new(clamp_i32(x), clamp_i32(y))
}

fn clamp_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// Deja pasar los clics de la píldora a la ventana de abajo. `tauri.conf.json` no
/// tiene esta opción. Corre en `setup`.
pub fn ignore_clicks(app: &AppHandle) -> tauri::Result<()> {
    match app.get_webview_window(PILL_LABEL) {
        Some(window) => window.set_ignore_cursor_events(true),
        None => Ok(()),
    }
}

/// Muestra u oculta la píldora. Al mostrarla, recalcula la posición en el monitor
/// principal, por si cambió el monitor o la escala. Nunca le da el foco.
#[tauri::command]
pub fn set_pill_visible(app: AppHandle, visible: bool) {
    let Some(window) = app.get_webview_window(PILL_LABEL) else {
        return;
    };
    let result = if visible {
        place_on_primary_monitor(&window).and_then(|()| set_shown(&window, true))
    } else {
        set_shown(&window, false)
    };
    if let Err(e) = result {
        eprintln!("dicta-me: no se pudo mostrar u ocultar la píldora. {e}");
    }
}

/// Muestra u oculta la ventana sin activarla.
///
/// `WebviewWindow::show` usa `SW_SHOW`, que activa la ventana si dicta-me es la app del
/// frente, aunque no admita el foco. Al dictar en una ventana propia, como la del primer
/// arranque, Ctrl+V llegaría a la píldora (ADR 0025).
#[cfg(windows)]
fn set_shown(window: &WebviewWindow, shown: bool) -> tauri::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNA, ShowWindow};

    let hwnd = window.hwnd()?;
    // También oculta por aquí: Tauri no sabe que la ventana se ve, y `hide` no haría nada.
    let command = if shown { SW_SHOWNA } else { SW_HIDE };
    // SAFETY: `hwnd` es de una ventana viva, y el comando corre en el hilo principal, que
    // es su dueño. El resultado solo dice si antes se veía.
    let _ = unsafe { ShowWindow(hwnd, command) };
    Ok(())
}

#[cfg(not(windows))]
fn set_shown(window: &WebviewWindow, shown: bool) -> tauri::Result<()> {
    if shown { window.show() } else { window.hide() }
}

fn place_on_primary_monitor(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        // Sin monitor principal, la ventana se queda donde está.
        return Ok(());
    };
    let position = pill_position(
        *monitor.work_area(),
        window.outer_size()?,
        monitor.scale_factor(),
    );
    window.set_position(position)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    #[test]
    fn rf05_pill_is_centered_above_the_taskbar() {
        // 1920 × 1080 con la barra de tareas de 48 px abajo.
        let position = pill_position(area(0, 0, 1920, 1032), PhysicalSize::new(420, 64), 1.0);

        assert_eq!(position, PhysicalPosition::new(750, 1032 - 64 - 24));
    }

    #[test]
    fn rf05_pill_position_respects_scale_factor() {
        // Escala de 150 %: la ventana de 420 × 64 px lógicos mide 630 × 96 px físicos.
        let position = pill_position(area(0, 0, 2560, 1368), PhysicalSize::new(630, 96), 1.5);

        assert_eq!(position, PhysicalPosition::new(965, 1368 - 96 - 36));
    }

    #[test]
    fn rf05_pill_position_respects_monitor_offset() {
        // Monitor principal a la derecha de otro, y uno que empieza más arriba.
        let right = pill_position(area(1920, 0, 1920, 1032), PhysicalSize::new(420, 64), 1.0);
        let above = pill_position(
            area(-1280, -400, 1280, 984),
            PhysicalSize::new(420, 64),
            1.0,
        );

        assert_eq!(right, PhysicalPosition::new(1920 + 750, 944));
        assert_eq!(
            above,
            PhysicalPosition::new(-1280 + 430, -400 + 984 - 64 - 24)
        );
    }
}
