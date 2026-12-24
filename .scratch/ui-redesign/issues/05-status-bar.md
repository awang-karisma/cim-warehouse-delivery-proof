# 05: Status bar, Unggah sekarang and stopped-upload banner

**What to build:** Every page has a status bar at the bottom showing each archive's upload state and progress, and an "Unggah sekarang" button with a dropdown to upload only one archive. A stopped upload shows a red banner on every page with a fix button.

**Blocked by:** 04

**Status:** ready-for-human

- [x] A GPUI Kit `StatusBar` at the bottom of the shell shows one segment per configured archive with its state (idle, uploading with photos done of total and current Customer or Supplier and date, stopped) from the `Uploader` entities in `src/shell/uploads.rs`
- [x] "Unggah sekarang" is a `DropdownButton`: the main click uploads both archives, the menu uploads only Pengiriman or only Penerimaan Barang; Ctrl+U runs the main click
- [x] The upload views inside the workspaces (`src/upload_now_view.rs`) are replaced by the status bar
- [x] A stopped upload (`Shell::upload_problems`) shows an `Alert::error` banner at the top of every page with the reason and a fix button ("Buka Pengaturan" or "Coba lagi"), can't be closed while the problem lasts, and the archive's status segment turns red
- [x] The tray tooltip still works as today
- [x] Which segment state, banner and button to show for each archive state is unit-tested
- [x] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768 with a wrong token and a working one

## Comments

Done in `src/shell/status_bar.rs` (segment state, banner and fix button, "Unggah sekarang" targets, Ctrl+U; all unit-tested), `MainWindow::status_bar` / `MainWindow::banners` in `src/shell/main_window.rs`, and `Uploader` in `src/shell/uploads.rs` (`is_configured`, `last_result`, `photo_errors`). `src/upload_now_view.rs` now only holds `MakeEngine` and `UploadPassFinished`.

Checked in the real window at 1366 × 768 in both languages: a rejected token shows the red banner with "Buka Pengaturan", the red "Berhenti" segment and a banner that stays on every page; the dropdown menu, its entries and Ctrl+U start the passes; an idle pass and a forced progress state ("Mengunggah 3 dari 10 foto: …" with a progress bar) render. Not checked, so one box stays open: a pass with a real working token uploading real photos (needs live Discord credentials, and nothing was written to the OS keyring).

Left for a person:
- [ ] Run once with the real bot token: the segments, progress and "Unggah sekarang" while photos upload (needs live credentials).
- Notes: the Penerimaan Barang segment appears after the first upload pass finds it configured (a newly saved Supplier setting shows on the next pass or "Unggah sekarang"); the tray is unchanged; the Windows look of the bar is for the office PC.
