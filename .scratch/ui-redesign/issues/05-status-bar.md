# 05: Status bar, Unggah sekarang and stopped-upload banner

**What to build:** Every page has a status bar at the bottom showing each archive's upload state and progress, and an "Unggah sekarang" button with a dropdown to upload only one archive. A stopped upload shows a red banner on every page with a fix button.

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] A GPUI Kit `StatusBar` at the bottom of the shell shows one segment per configured archive with its state (idle, uploading with photos done of total and current Customer or Supplier and date, stopped) from the `Uploader` entities in `src/shell/uploads.rs`
- [ ] "Unggah sekarang" is a `DropdownButton`: the main click uploads both archives, the menu uploads only Pengiriman or only Penerimaan Barang; Ctrl+U runs the main click
- [ ] The upload views inside the workspaces (`src/upload_now_view.rs`) are replaced by the status bar
- [ ] A stopped upload (`Shell::upload_problems`) shows an `Alert::error` banner at the top of every page with the reason and a fix button ("Buka Pengaturan" or "Coba lagi"), can't be closed while the problem lasts, and the archive's status segment turns red
- [ ] The tray tooltip still works as today
- [ ] Which segment state, banner and button to show for each archive state is unit-tested
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768 with a wrong token and a working one
