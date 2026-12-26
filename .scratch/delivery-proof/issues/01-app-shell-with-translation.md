# 01: App shell with translation

**What to build:** Running Bukti Kirim puts an icon in the system tray and opens the main window. Closing the window hides it to the tray. "Show window" or a double-click on the tray icon brings back the same window, never a second one. "Quit" in the tray is the only way to exit. Started with `--start-hidden`, the app shows only the tray icon. The window has an About section showing the embedded version and commit.

All UI text comes from the translation system, with Indonesian and English catalogs (Project Fluent) built into the app. The first language follows the computer: English when its language is English, Indonesian otherwise. A language switch in the window changes the window and tray menu text immediately. Follow the tray, window and lifetime patterns and the exact crate pins in the tray/HEIC prototype findings.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [x] The tray icon appears with "Show window" and "Quit" items on Linux and Windows; its tooltip shows the display name
- [x] Closing the window leaves the app running in the tray; "Show window" and a double-click reopen it, or bring the existing window to the front
- [x] "Quit" from the tray exits the process; nothing else does
- [x] `--start-hidden` starts with no window, only the tray icon
- [x] About shows the display name, version and commit from the embedded build info; `--version` is unchanged and not translated
- [x] Indonesian and English catalogs exist, and the window and tray menu use no hard-coded UI text
- [x] The first language comes from the computer's language (`en*` → English, anything else → Indonesian); a message missing from a catalog falls back to Indonesian
- [x] The language switch re-renders the open window and the tray menu without a restart, and the choice persists across restarts
- [x] A test fails if the two catalogs don't define exactly the same message keys, or if either catalog fails to parse
- [x] Bundled files are found next to the executable, not by a path from the build machine
- [x] Manual check on the office Windows PC of the items the prototype findings mark "not separately confirmed": the tray (re-activating the existing window, quitting) and closing to the tray
- [ ] Manual check on the office Windows PC: starting tray-only (`--start-hidden`, as at boot) shows only the tray icon

## Comments

Landed on `dev` in `28d29f1` and `2e69d7b` (2026-12-18). Only the Windows manual check below is left, for a human on the office PC.

- **Windows check, 2026-12-25:** the maintainer confirmed on the office PC that the tray and closing to the tray work. Starting tray-only wasn't mentioned, so that box stays open; tick it and set `Status: done` once seen.

- **Pending: Windows manual check** (last box) on the office PC: tray icon and both menu items, tooltip "Bukti Kirim", double-click and "Show window" re-activating the existing window (never a second one), closing the window to the tray, `--start-hidden` showing only the tray icon, "Quit" exiting, the language switch updating window and tray menu, and the choice surviving a restart. The Windows build was not compiled locally (no Windows target on the dev machine); CI is the first Windows compile.
- **Verified on Linux (Hyprland, Wayland)** with a debug build: tray menu items and tooltip read over D-Bus (`busctl`); "Show window" and SNI Activate bring back the same single window; closing the window (`hyprctl`) leaves the process and tray running; "Quit" exits; `--start-hidden` opens no window; first language is English for `LANG=en_US.UTF-8` and Indonesian for `id_ID` and `de_DE`; switching to Bahasa Indonesia (clicked via the GPUI Kit driver) re-rendered the window and relabelled the tray menu at once, wrote `language = "id"` to `preferences.toml`, and a restart under an English locale came up in Indonesian.
- **Deviation, Linux click:** `ksni` never reports a double-click; the StatusNotifierItem host's "activate" (usually a single left click) arrives as a left click, so on Linux a left click opens the window. Windows uses the double-click.
- **Windows console:** release builds on Windows use `windows_subsystem = "windows"`, so no console window appears (closing it would have killed the app, bypassing "Quit"). `--version` still prints when its output is captured, as CI does, but prints nothing in an interactive console on Windows. Check the CI "Check embedded version" step on the first Windows run.
- **Preferences:** the language is kept in `preferences.toml` in the app's config folder (`dirs::config_dir()/warehouse-delivery-proof`, see `src/paths.rs`), written only when staff choose a language. Ticket 09 may fold it into the settings file; ticket 03's temporary config should use `paths::config_dir()` too.
- **Bundled files:** nothing is bundled yet (catalogs are embedded, the tray icon is drawn in code). `paths::bundle_dir()` resolves the folder next to `current_exe()` for ticket 02's HEIC sample.
- **GPUI Kit's own component strings** (dialog buttons and the like) have no Indonesian translation upstream; `component::set_locale` is still called on every switch so they follow when one exists.
- **CI:** the verify and Linux build jobs now install `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libwayland-dev libvulkan-dev` for GPUI. Not run in CI yet.
- **Adding text:** add the key to both `locales/id.ftl` and `locales/en.ftl`; use `cx.t("key")` in the shell or `Message::new("key").arg(…)` elsewhere. A test scans `src/` (outside `#[cfg(test)]` modules) for both forms and fails on unknown keys.
- A `driver` Cargo feature enables `gpui_kit::driver` for scripted GUI checks in debug builds (see README).
