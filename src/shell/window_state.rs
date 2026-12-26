//! Opening the main window the way staff left it, and remembering how they
//! leave it. The rules live in [`crate::preferences::WindowState::placement`];
//! this module only converts to and from GPUI and saves the file.

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, App, Bounds, Entity, Pixels, WindowBounds, point, px, size};

use super::Shell;
use crate::preferences::{Preferences, WindowPlacement, WindowRect, WindowState};

/// The window's size when it is un-maximised and no earlier size is known;
/// it fits the office PC's 1366 × 768 screen.
const DEFAULT_SIZE: (f32, f32) = (1100., 700.);

/// Moving or resizing the window saves its state once it has been still
/// this long, so a drag doesn't write the file on every step.
const SAVE_DELAY: Duration = Duration::from_secs(1);

/// The bounds to open the main window with.
pub(super) fn opening_bounds(cx: &App) -> WindowBounds {
    let saved = cx
        .global::<Shell>()
        .preferences_path
        .as_deref()
        .map(Preferences::load)
        .and_then(|preferences| preferences.window);
    let screens: Vec<WindowRect> = cx
        .displays()
        .iter()
        .map(|display| rect(display.bounds()))
        .collect();
    let default = || Bounds::centered(None, size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)), cx);
    match WindowState::placement(saved.as_ref(), &screens) {
        WindowPlacement::Windowed(saved) => WindowBounds::Windowed(bounds(saved)),
        WindowPlacement::Maximized(restore) => {
            WindowBounds::Maximized(restore.map(bounds).unwrap_or_else(default))
        }
    }
}

/// Keeps the window's state saved from now on: after it moves or resizes,
/// when it closes (to the tray) and when the app quits.
pub(super) fn track<V: 'static>(handle: AnyWindowHandle, view: &Entity<V>, cx: &mut App) {
    let _ = handle.update(cx, |_, window, cx| {
        remember(state(window.window_bounds()), cx);
        view.update(cx, |_, cx| {
            cx.observe_window_bounds(window, |_, window, cx| {
                remember(state(window.window_bounds()), cx);
            })
            .detach();
        });
        window.on_window_should_close(cx, |window, cx| {
            remember(state(window.window_bounds()), cx);
            save_now(cx);
            true
        });
    });
}

/// Writes the latest state if it changed since the last save.
pub(super) fn save_now(cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    let (Some(state), Some(path)) = (shell.window_state.latest, shell.preferences_path.clone())
    else {
        return;
    };
    if shell.window_state.saved == Some(state) {
        return;
    }
    let mut preferences = Preferences::load(&path);
    preferences.window = Some(state);
    match preferences.save(&path) {
        Ok(()) => shell.window_state.saved = Some(state),
        Err(error) => log::warn!("cannot save the window state: {}", error.message()),
    }
}

/// The window's state as last seen, and as last saved.
#[derive(Default)]
pub(super) struct Tracked {
    latest: Option<WindowState>,
    saved: Option<WindowState>,
    save_scheduled: bool,
}

fn remember(state: WindowState, cx: &mut App) {
    let tracked = &mut cx.global_mut::<Shell>().window_state;
    if tracked.latest == Some(state) {
        return;
    }
    tracked.latest = Some(state);
    if tracked.save_scheduled {
        return;
    }
    tracked.save_scheduled = true;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        cx.update(|cx| {
            cx.global_mut::<Shell>().window_state.save_scheduled = false;
            save_now(cx);
        });
    })
    .detach();
}

fn state(bounds: WindowBounds) -> WindowState {
    let (restore, maximized) = match bounds {
        WindowBounds::Windowed(bounds) => (bounds, false),
        WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => (bounds, true),
    };
    let rect = rect(restore);
    WindowState {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        maximized,
    }
}

fn rect(bounds: Bounds<Pixels>) -> WindowRect {
    WindowRect {
        x: bounds.origin.x.as_f32(),
        y: bounds.origin.y.as_f32(),
        width: bounds.size.width.as_f32(),
        height: bounds.size.height.as_f32(),
    }
}

fn bounds(rect: WindowRect) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(rect.x), px(rect.y)),
        size: size(px(rect.width), px(rect.height)),
    }
}
