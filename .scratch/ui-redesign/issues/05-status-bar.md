# 05: Status bar, Unggah sekarang and stopped-upload banner

**What to build:** Every page has a status bar at the bottom showing each archive's upload state and progress, and an "Unggah sekarang" button with a dropdown to upload only one archive. A stopped upload shows a red banner on every page with a fix button.

**Blocked by:** 04

**Status:** done

- [x] A GPUI Kit `StatusBar` at the bottom of the shell shows one segment per configured archive with its state (idle, uploading with photos done of total and current Customer or Supplier and date, stopped) from the `Uploader` entities in `src/shell/uploads.rs`
- [x] "Unggah sekarang" is a `DropdownButton`: the main click uploads both archives, the menu uploads only Pengiriman or only Penerimaan Barang; Ctrl+U runs the main click
- [x] The upload views inside the workspaces (`src/upload_now_view.rs`) are replaced by the status bar
- [x] A stopped upload (`Shell::upload_problems`) shows an `Alert::error` banner at the top of every page with the reason and a fix button ("Buka Pengaturan" or "Coba lagi"), can't be closed while the problem lasts, and the archive's status segment turns red
- [x] The tray tooltip still works as today
- [x] Which segment state, banner and button to show for each archive state is unit-tested
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window at 1366 × 768 with a wrong token and a working one

## Comments

Done in `src/shell/status_bar.rs` (segment state, banner and fix button, "Unggah sekarang" targets, Ctrl+U; all unit-tested), `MainWindow::status_bar` / `MainWindow::banners` in `src/shell/main_window.rs`, and `Uploader` in `src/shell/uploads.rs` (`is_configured`, `last_result`, `photo_errors`). `src/upload_now_view.rs` now only holds `MakeEngine` and `UploadPassFinished`.

Checked in the real window at 1366 × 768 in both languages: a rejected token shows the red banner with "Buka Pengaturan", the red "Berhenti" segment and a banner that stays on every page; the dropdown menu, its entries and Ctrl+U start the passes; an idle pass and a forced progress state ("Mengunggah 3 dari 10 foto: …" with a progress bar) render. Not checked, so one box stays open: a pass with a real working token uploading real photos (needs live Discord credentials, and nothing was written to the OS keyring).

Left for a person:
- [x] Run once with the real bot token: the segments, progress and "Unggah sekarang" while photos upload (needs live credentials).
- Notes: the Penerimaan Barang segment appears after the first upload pass finds it configured (a newly saved Supplier setting shows on the next pass or "Unggah sekarang"); the tray is unchanged; the Windows look of the bar is for the office PC.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - Working token: the Pengiriman segment shows the progress bar and "Mengunggah n dari m foto: <Customer>, <date>", then the pass result; "Unggah sekarang" shows a spinner while a pass runs.
  - Wrong token: once a pass calls Discord, the red banner "Pengiriman — Unggahan berhenti sampai masalah ini diperbaiki: Discord menolak token bot. Periksa token lalu coba lagi." appears with "Buka Pengaturan", the segment turns red "Berhenti", and "Buka Pengaturan" opens Pengaturan → Koneksi Discord. The token never reached the log.
  - Broken Supplier forum: only the Penerimaan Barang segment and banner turn red; Pengiriman keeps uploading.
  - Follow-ups: (1) with a wrong token and nothing to upload, no pass calls Discord, so nothing turns red until the next photo arrives (the background identity check gets 401 but only adds "identitas Pelanggan memerlukan perhatian" to the tooltip and a Perlu Perhatian badge). (2) The Supplier banner says "Forum bukti atau salah satu post pelanggannya sudah tidak ada di Discord", naming a Customer Post for the Supplier archive.
