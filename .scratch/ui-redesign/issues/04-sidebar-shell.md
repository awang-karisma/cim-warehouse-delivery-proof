# 04: Sidebar shell and window

**What to build:** The tab bar becomes a left sidebar: Perlu Perhatian, Foto Masuk, Pengiriman and Penerimaan Barang in that order, Pengaturan in the footer. The window opens maximised the first time and remembers its size, position and maximised state, starts on Foto Masuk, and the close-to-tray hint is gone.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] `src/shell/main_window.rs` uses a GPUI Kit `Sidebar` (not collapsible, about 220 px) instead of the `TabBar`, with the pages in the order above and Pengaturan in `SidebarFooter`
- [ ] Perlu Perhatian is a sidebar item with a `Badge` count of Attention Items; until ticket 06 the page may be a placeholder listing today's notices, and no other item shows a count
- [ ] The app opens on Foto Masuk
- [ ] The window opens maximised the first time; its size, position and maximised state are saved in `src/preferences.rs` and restored; a saved position that no longer fits a screen opens maximised
- [ ] The close-to-tray hint is removed from the window
- [ ] Ctrl+1–4 switch to the sidebar pages in order
- [ ] Restoring the window state, including an off-screen position, is unit-tested
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768; the maximised start is a manual check on the office PC
