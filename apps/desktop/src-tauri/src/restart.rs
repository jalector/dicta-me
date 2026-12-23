//! Reinicio de la sesión para aplicar los ajustes con la app abierta (RF-07). Ver
//! ADR 0022.
//!
//! La sesión lee los ajustes una sola vez, al arrancar. Para aplicar un cambio se
//! suelta y se arranca otra, que reutiliza el modelo cargado. Soltarla mientras graba
//! perdería el audio, así que antes se pausa: en pausa ignora el atajo.

use tauri::{AppHandle, Manager};

use crate::state::{AppState, AppStatus, Runtime};
use crate::tray;

/// Qué hacer en cada `AppStatus` para poder soltar la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartStep {
    /// Esperar a que termine el dictado, con su historial y su pegado (RNF-08).
    Wait,
    /// Pedir la pausa y esperar a que la sesión la confirme.
    Pause,
    /// No hay ningún dictado en curso ni puede empezar otro.
    Restart,
    /// La app se cierra: no hay nada que reiniciar.
    Abort,
}

pub fn restart_step(status: AppStatus) -> RestartStep {
    match status {
        AppStatus::Starting | AppStatus::Busy => RestartStep::Wait,
        AppStatus::Ready => RestartStep::Pause,
        AppStatus::Paused | AppStatus::Unavailable(_) => RestartStep::Restart,
        AppStatus::Quitting => RestartStep::Abort,
    }
}

/// Reinicia la sesión con los ajustes guardados y conserva la pausa. Espera a que
/// termine un dictado en curso. No hace nada si la app se está cerrando.
///
/// Nunca corre en el hilo principal: puede esperar varios segundos. `runtime` es el
/// contenido del candado, que quien llama conserva hasta terminar.
// SPEC 05, paso 4: los comandos de ajustes la llaman.
#[expect(dead_code)]
pub fn restart(app: &AppHandle, runtime: &mut Runtime) {
    let state = app.state::<AppState>();
    let was_paused = state.status() == AppStatus::Paused;

    let settled = settle(&state, || {
        if let Some(session) = &runtime.session {
            session.pause();
        }
    });
    if !settled || state.restarting().is_none() {
        return;
    }
    tray::refresh(app);

    // Soltarla quita el atajo anterior antes de registrar el nuevo.
    drop(runtime.session.take());
    crate::launch(app, runtime, was_paused);
}

/// Espera hasta que se pueda soltar la sesión. Devuelve `false` si la app se cierra.
///
/// La sesión ignora la pausa si un dictado empezó justo antes. Por eso se vuelve a
/// pedir cada vez que la app queda en `Ready`.
fn settle(state: &AppState, pause: impl Fn()) -> bool {
    let (mut status, mut seen) = state.snapshot();
    loop {
        match restart_step(status) {
            RestartStep::Restart => return true,
            RestartStep::Abort => return false,
            RestartStep::Pause => pause(),
            RestartStep::Wait => {}
        }
        (status, seen) = state.wait_change(seen);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc;
    use std::thread;

    use dicta_core::state::SessionState;

    use crate::state::StartFailure;

    use super::*;

    #[test]
    fn rf07_restart_step_for_every_status() {
        let rows = [
            (AppStatus::Starting, RestartStep::Wait),
            (AppStatus::Ready, RestartStep::Pause),
            (AppStatus::Busy, RestartStep::Wait),
            (AppStatus::Paused, RestartStep::Restart),
            (
                AppStatus::Unavailable(StartFailure::ModelMissing),
                RestartStep::Restart,
            ),
            (
                AppStatus::Unavailable(StartFailure::Hotkey),
                RestartStep::Restart,
            ),
            (
                AppStatus::Unavailable(StartFailure::Other),
                RestartStep::Restart,
            ),
            (AppStatus::Quitting, RestartStep::Abort),
        ];

        for (status, expected) in rows {
            assert_eq!(restart_step(status), expected, "{status:?}");
        }
    }

    #[test]
    fn rf07_pauses_again_after_a_dictation_that_slipped_in() {
        let state = AppState::new();
        state.started();
        let pauses = Cell::new(0);

        let settled = settle(&state, || {
            pauses.set(pauses.get() + 1);
            if pauses.get() == 1 {
                // El atajo llegó antes que la pausa, y la sesión la ignoró.
                state.session_changed(SessionState::Recording);
                state.session_changed(SessionState::Idle);
            } else {
                state.session_changed(SessionState::Paused);
            }
        });

        assert!(settled);
        assert_eq!(pauses.get(), 2);
        assert_eq!(state.status(), AppStatus::Paused);
    }

    #[test]
    fn rf07_quitting_wakes_a_waiting_restart() {
        let state = AppState::new();
        state.started();
        let (waiting, is_waiting) = mpsc::channel();

        thread::scope(|scope| {
            // La sesión nunca confirma la pausa: el reinicio se queda esperando.
            let restart = scope.spawn(|| settle(&state, || waiting.send(()).expect("receptor")));
            is_waiting.recv().expect("el reinicio pidió la pausa");

            assert!(state.begin_quit());

            assert!(!restart.join().expect("el reinicio terminó"));
        });
    }
}
