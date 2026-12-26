# 10: Notifications through GPUI Kit

**What to build:** Operating-system notifications go through GPUI Kit instead of notify_rust, show as Bukti Kirim, and open Perlu Perhatian when clicked.

**Blocked by:** 06

**Status:** ready-for-human

- [x] `notify_rust` is replaced by GPUI Kit `Notification` with system delivery; the dependency is removed if nothing else uses it
- [x] The app calls `App::set_app_identity` early at startup with the app's id and display name
- [x] Clicking a notification brings the window to the front on Perlu Perhatian
- [x] The existing rules for when to notify and the modal fallback in `src/shell/attention.rs` are kept and stay tested
- [x] Every new piece of UI text exists in both catalogs
- [x] Manual check on the office PC: the notification shows as Bukti Kirim, not Windows PowerShell
- [ ] Manual check on the office PC: clicking a notification opens Perlu Perhatian

## Comments

- Delivery goes through `App::show_system_notification` (the call GPUI Kit's `Notification::system()` makes), not through a `Notification` pushed on a window: that needs an open window, and the app mostly notifies while the window is closed to the tray. `DesktopNotifier` in `src/shell/attention.rs` posts with tag `NOTIFICATION_TAG`; `page_for_notification` maps a clicked tag to a page (tested).
- GPUI keeps one response handler. `gpui_kit::init` installs one that only knows GPUI Kit's own toasts, so `shell::run` registers its own right after, which sends a click to `request_page`: activate the app, open the window if closed, and show `Page::Attention` through `Shell::requested_page` (taken by `MainWindow`).
- `App::set_app_identity(CARGO_PKG_NAME, "Bukti Kirim")` runs first in `shell::run`.
- GPUI cannot report whether the system showed a notification, so `DesktopNotifier::send` always counts as delivered and the modal fallback (`modal_required`) no longer fires from a failed post. The function and its tests are kept.
- Platforms: Windows (toast via the `windows` crate and a registry AUMID entry; no DLL to package; clicks reported), Linux (freedesktop notification through notify-rust inside gpui_platform_linux; clicks reported when the daemon supports actions; needs a notification daemon). `notify-rust` is removed from Cargo.toml; it stays in Cargo.lock only as a dependency of gpui_platform_linux.
- Not done: the manual check on the office PC (notification titled Bukti Kirim, not Windows PowerShell; click opens Perlu Perhatian). No notification daemon ran on the dev machine, so the click was not tried on Linux either. No new UI strings.
- **Windows check, 2026-12-25:** the maintainer confirmed on the office PC that notifications show as Bukti Kirim. The click opening Perlu Perhatian wasn't mentioned, so that box stays open.
