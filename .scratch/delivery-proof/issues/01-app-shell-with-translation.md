# 01: App shell with translation

**What to build:** Running Bukti Kirim puts an icon in the system tray and opens the main window. Closing the window hides it to the tray. "Show window" or a double-click on the tray icon brings back the same window, never a second one. "Quit" in the tray is the only way to exit. Started with `--start-hidden`, the app shows only the tray icon. The window has an About section showing the embedded version and commit.

All UI text comes from the translation system, with Indonesian and English catalogs (Project Fluent) built into the app. The first language follows the computer: English when its language is English, Indonesian otherwise. A language switch in the window changes the window and tray menu text immediately. Follow the tray, window and lifetime patterns and the exact crate pins in the tray/HEIC prototype findings.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The tray icon appears with "Show window" and "Quit" items on Linux and Windows; its tooltip shows the display name
- [ ] Closing the window leaves the app running in the tray; "Show window" and a double-click reopen it, or bring the existing window to the front
- [ ] "Quit" from the tray exits the process; nothing else does
- [ ] `--start-hidden` starts with no window, only the tray icon
- [ ] About shows the display name, version and commit from the embedded build info; `--version` is unchanged and not translated
- [ ] Indonesian and English catalogs exist, and the window and tray menu use no hard-coded UI text
- [ ] The first language comes from the computer's language (`en*` → English, anything else → Indonesian); a message missing from a catalog falls back to Indonesian
- [ ] The language switch re-renders the open window and the tray menu without a restart, and the choice persists across restarts
- [ ] A test fails if the two catalogs don't define exactly the same message keys, or if either catalog fails to parse
- [ ] Bundled files are found next to the executable, not by a path from the build machine
- [ ] Manual check on the office Windows PC of the items the prototype findings mark "not separately confirmed": re-activating the existing window, closing to the tray, starting tray-only, and quitting
