//! The tray icon and its menu ("Show window", "Quit").
//!
//! Built on GPUI's main thread: on Windows `tray-icon` needs a thread with a
//! Win32 message loop, and GPUI's main thread is one. On Linux the `ksni`
//! backend talks D-Bus from its own thread, with no GTK loop. GPUI has no way
//! to be woken by tray events, so a foreground task polls them every 100 ms.

use std::time::Duration;

use gpui_kit::{App, Global};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::Translate;
use crate::build_info::DISPLAY_NAME;
use crate::i18n::Message;

const SHOW_ID: &str = "show";
const QUIT_ID: &str = "quit";
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Kept as a global: dropping the `TrayIcon` removes the icon.
struct Tray {
    icon: TrayIcon,
    show: MenuItem,
    quit: MenuItem,
}

impl Global for Tray {}

pub(super) fn available(cx: &App) -> bool {
    cx.try_global::<Tray>().is_some()
}

/// Creates the tray icon and starts polling its events.
pub fn start(cx: &mut App) {
    match build(cx) {
        Ok(tray) => cx.set_global(tray),
        // Without a tray the window can't be reopened once closed, but the app
        // is still usable while it's open. Logged for the maintainer.
        Err(err) => log::error!("cannot create the tray icon: {err}"),
    }

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(POLL_INTERVAL).await;
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                cx.update(|cx| match event.id.as_ref() {
                    SHOW_ID => super::show_window(cx),
                    QUIT_ID => cx.quit(),
                    _ => {}
                });
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if opens_window(&event) {
                    cx.update(super::show_window);
                }
            }
        }
    })
    .detach();
}

/// Sets the menu text and tooltip in the active language.
pub fn retranslate(cx: &mut App) {
    let show = cx.t("tray-show");
    let quit = cx.t("tray-quit");
    if let Some(tray) = cx.try_global::<Tray>() {
        tray.show.set_text(show);
        tray.quit.set_text(quit);
        if let Err(err) = tray.icon.set_tooltip(Some(tooltip(cx))) {
            log::warn!("cannot set the tray tooltip: {err}");
        }
    }
}

/// Idle, uploading or stopped by a problem: the tooltip when nothing else
/// needs staff.
fn status(problem: Option<&str>, uploading: bool) -> Message {
    let message = match (problem, uploading) {
        (Some(problem), _) => Message::new("tray-tooltip-problem").arg("problem", problem),
        (None, true) => Message::new("tray-tooltip-uploading"),
        (None, false) => Message::new("tray-tooltip-idle"),
    };
    message.arg("app", DISPLAY_NAME)
}

/// The upload status, or the attention states requiring staff action.
fn tooltip(cx: &App) -> String {
    let shell = cx.global::<super::Shell>();
    let problem = super::upload_problem(cx);
    let mut parts = Vec::new();
    if shell.organizer_attention {
        parts.push(cx.t("intake-attention-notice"));
    }
    if shell.identity_attention[super::UploadKind::Customer.index()] {
        parts.push(cx.t("tray-identity-attention"));
    }
    if shell.identity_attention[super::UploadKind::Supplier.index()] {
        parts.push(cx.t("tray-supplier-identity-attention"));
    }
    if parts.is_empty() {
        let uploading = super::uploads::any_running(cx);
        return fit_tooltip(&cx.message(&status(problem.as_deref(), uploading)));
    }
    if problem.is_some() {
        parts.push(cx.t("tray-uploads-stopped"));
    }
    fit_tooltip(
        &parts
            .iter()
            .map(|part| part.as_ref())
            .collect::<Vec<&str>>()
            .join(" — "),
    )
}

/// Windows shows at most 127 UTF-16 units of a tray tooltip (and `tray-icon`
/// drops the terminator of a longer one), so longer text is cut with "…".
fn fit_tooltip(text: &str) -> String {
    const MAX_UNITS: usize = 127;
    if text.encode_utf16().count() <= MAX_UNITS {
        return text.to_owned();
    }
    let mut fitted = String::new();
    let mut units = 1; // the ellipsis
    for c in text.chars() {
        units += c.len_utf16();
        if units > MAX_UNITS {
            break;
        }
        fitted.push(c);
    }
    fitted.truncate(fitted.trim_end().len());
    fitted.push('…');
    fitted
}

fn build(cx: &App) -> Result<Tray, Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(SHOW_ID, cx.t("tray-show"), true, None);
    let quit = MenuItem::with_id(QUIT_ID, cx.t("tray-quit"), true, None);
    let menu = Menu::new();
    menu.append(&show)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit)?;
    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(DISPLAY_NAME)
        .with_title(DISPLAY_NAME)
        .with_icon(icon()?)
        .build()?;
    Ok(Tray { icon, show, quit })
}

/// Double-click on Windows. On Linux the StatusNotifierItem host decides which
/// click "activates" the icon (usually a single left click); `ksni` reports
/// that as a left click and never as a double-click.
fn opens_window(event: &TrayIconEvent) -> bool {
    match event {
        TrayIconEvent::DoubleClick {
            button: tray_icon::MouseButton::Left,
            ..
        } => true,
        #[cfg(target_os = "linux")]
        TrayIconEvent::Click {
            button: tray_icon::MouseButton::Left,
            ..
        } => true,
        _ => false,
    }
}

/// A 32×32 icon drawn in code, so there is no file to ship or find: a white
/// check mark on a blue disc.
fn icon() -> Result<Icon, tray_icon::BadIcon> {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) / 2.0;
    // The check mark: two strokes, (8,16)→(14,22) and (14,22)→(24,10).
    let strokes = [((8.0, 16.0), (14.0, 22.0)), ((14.0, 22.0), (24.0, 10.0))];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32, y as f32);
            let inside = (fx - center).hypot(fy - center) <= 15.5;
            let on_check = strokes
                .iter()
                .any(|&(a, b)| distance_to_segment((fx, fy), a, b) <= 1.8);
            let pixel = match (inside, on_check) {
                (false, _) => [0, 0, 0, 0],
                (true, true) => [255, 255, 255, 255],
                (true, false) => [37, 99, 235, 255],
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE)
}

fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

#[cfg(test)]
mod tests {
    use super::{DISPLAY_NAME, Message, fit_tooltip, status};

    #[test]
    fn the_status_is_idle_uploading_or_the_problem() {
        let app = |message: Message| message.arg("app", DISPLAY_NAME);
        assert_eq!(status(None, false), app(Message::new("tray-tooltip-idle")));
        assert_eq!(
            status(None, true),
            app(Message::new("tray-tooltip-uploading"))
        );
        assert_eq!(
            status(Some("Token rejected"), true),
            app(Message::new("tray-tooltip-problem").arg("problem", "Token rejected"))
        );
    }

    #[test]
    fn a_short_tooltip_is_kept() {
        assert_eq!(fit_tooltip("Bukti Kirim"), "Bukti Kirim");
    }

    #[test]
    fn a_long_tooltip_is_cut_to_what_windows_shows() {
        let long = "Bukti Kirim: unggahan berhenti. ".repeat(10);
        let fitted = fit_tooltip(&long);
        assert!(fitted.encode_utf16().count() <= 127, "{fitted}");
        assert!(fitted.ends_with('…'), "{fitted}");
        assert!(long.starts_with(fitted.trim_end_matches('…')));
    }
}
