//! Remembers the main window geometry across restarts.

use tauri::{Manager, PhysicalPosition, PhysicalSize, Runtime, Window, WindowEvent};

use flexuml_storage::WindowState;

use crate::commands::AppState;

const MIN_SIDE: u32 = 400;
const MAX_SIDE: u32 = 20_000;

/// Applies the saved size, position and maximised state to the main window.
pub fn restore<R: Runtime>(app: &tauri::App<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let saved = app.state::<AppState>().settings.get().window;
    if (MIN_SIDE..=MAX_SIDE).contains(&saved.width) && (MIN_SIDE..=MAX_SIDE).contains(&saved.height)
    {
        let _ = window.set_size(PhysicalSize::new(saved.width, saved.height));
    }
    if let (Some(x), Some(y)) = (saved.x, saved.y) {
        if is_on_a_monitor(&window, x, y) {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
    if saved.maximized {
        let _ = window.maximize();
    }
}

/// A saved position is only reused while it is still inside a connected monitor.
fn is_on_a_monitor<R: Runtime>(window: &tauri::WebviewWindow<R>, x: i32, y: i32) -> bool {
    window.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|monitor| {
            let origin = monitor.position();
            let size = monitor.size();
            x >= origin.x
                && y >= origin.y
                && i64::from(x) < i64::from(origin.x) + i64::from(size.width) - 40
                && i64::from(y) < i64::from(origin.y) + i64::from(size.height) - 40
        })
    })
}

/// Saves the geometry when the window is about to close.
pub fn track<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if !matches!(event, WindowEvent::CloseRequested { .. }) || window.label() != "main" {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let mut state = window.state::<AppState>().settings.get().window;
    state.maximized = maximized;
    if !maximized && !window.is_minimized().unwrap_or(false) {
        if let (Ok(size), Ok(position)) = (window.outer_size(), window.outer_position()) {
            state = WindowState {
                width: size.width,
                height: size.height,
                x: Some(position.x),
                y: Some(position.y),
                maximized: false,
            };
        }
    }
    let _ = window.state::<AppState>().settings.save_window(state);
}
