# 04: Sidebar shell and window

**What to build:** The tab bar becomes a left sidebar: Perlu Perhatian, Foto Masuk, Pengiriman and Penerimaan Barang in that order, Pengaturan in the footer. The window opens maximised the first time and remembers its size, position and maximised state, starts on Foto Masuk, and the close-to-tray hint is gone.

**Blocked by:** None (can start immediately).

**Status:** ready-for-human

- [x] `src/shell/main_window.rs` uses a GPUI Kit `Sidebar` (not collapsible, about 220 px) instead of the `TabBar`, with the pages in the order above and Pengaturan in `SidebarFooter`
- [x] Perlu Perhatian is a sidebar item with a `Badge` count of Attention Items; until ticket 06 the page may be a placeholder listing today's notices, and no other item shows a count
- [x] The app opens on Foto Masuk
- [x] The window opens maximised the first time; its size, position and maximised state are saved in `src/preferences.rs` and restored; a saved position that no longer fits a screen opens maximised
- [x] The close-to-tray hint is removed from the window
- [x] Ctrl+1–4 switch to the sidebar pages in order
- [x] Restoring the window state, including an off-screen position, is unit-tested
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window at 1366 × 768; the maximised start is a manual check on the office PC

## Comments

Done in `src/shell/`: `page.rs` (`Page`, sidebar order, `Page::START`, Ctrl+1–4 `key_bindings`), `main_window.rs` (`MainWindow::sidebar`, `MainWindow::banners`, `MainWindow::attention_page`), `window_state.rs` (`opening_bounds`, `track`, `save_now`) and `attention.rs` (`AttentionSummary`, `held_photo_count`). The rules for restoring the window are `WindowState::placement` in `src/preferences.rs`, saved as `[window]` in `preferences.toml`.

- **Count.** The Perlu Perhatian badge counts both archives' folder identity problems and similar-name warnings, a failed identity check as one item, and held photos (the ledger's and the open draft's). Unplaced Photos are not counted: they are only known from a full folder scan (`proof_folder::scan`, private to the core). Ticket 06 should add them when it collects Attention Items.
- **Placeholder page.** Until ticket 06, the page lists each non-zero kind with a "Buka …" button to the page where it is resolved today.
- **Layout for later tickets.** `MainWindow::render` builds a column: a row of the sidebar beside the content column, and nothing under it yet. Ticket 05 adds the status bar as that column's last child, under the sidebar and content. The content column (`id("content")`) starts with `MainWindow::banners`, where the stopped-upload `Alert` goes.
- **Real window (Linux, tiling compositor).** Checked with the `driver` feature: the sidebar order and names in both languages, Foto Masuk selected at start, Ctrl+1–4 and clicks switching pages, Pengaturan in the footer, and the language and `[window]` written to `preferences.toml` and read back after a restart. The compositor decides window sizes, so the 1366 × 768 layout, the restored size and position, and the maximised start were not observable here. The driver can't take screenshots on this platform, so the Badge's look wasn't seen either.

Left for a person on the office Windows PC:

- [ ] The first start opens maximised. A moved or resized window reopens where it was left, and a maximised one reopens maximised.
- [ ] A window saved on a screen that is gone reopens maximised.
- [x] The Badge count next to Perlu Perhatian looks right with a few Attention Items, at 1366 × 768.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - The Badge showed 1, 2 and 3 as Attention Items came and went, and reads well in both themes.
  - Window restore can't be judged on Hyprland: the compositor tiles the window, and the app saved `maximized = true` with the tiled size even after the window was floated and resized. The first maximised start, restore and the missing-screen case stay for the office Windows PC.
