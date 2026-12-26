# 03: Colours, sizes and Windows theme

**What to build:** Red means an error only, buttons are big enough to hit, labels don't cut off in Indonesian, and the app follows the Windows light or dark setting.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] Success messages use the success colour, never danger (`src/setup.rs`), and the current wizard and Photo Intake step uses the accent colour, not a red border (`src/photo_organizer_view.rs`)
- [x] No button is smaller than GPUI Kit's `Small` size (24 px); the `xsmall` suggestion buttons in `src/deliveries/details_editor.rs` are replaced
- [x] Fixed widths that cut off Indonesian labels are made flexible
- [x] The app follows the system light or dark appearance (`Theme::sync_system_appearance`) and updates when it changes
- [x] Notice, status and banner colours are readable in both themes
- [x] Checked in the real window in both themes and both languages at 1366 × 768
- [x] The app follows the Windows theme on the office PC

## Comments

- Done: `src/severity.rs` (`Severity`, `setup_status`) picks success/info/error colour for the wizard status line in `src/setup.rs`; the Photo Intake current step uses `primary` in `src/photo_organizer_view.rs`; blockers, photo warnings and similar-name/identity warnings use the `warning` colour instead of `danger` (`photo_organizer_view.rs`, `src/deliveries/table_view.rs`); suggestion buttons in `src/deliveries/details_editor.rs` are `small`; fixed 320/240 px widths there and in the table toolbar are now `w_full` with min/max; `Theme::sync_system_appearance` runs when the main window opens and on `observe_window_appearance` (`src/shell/mod.rs`).
- The startup panic found here (`refresh_tray` called while an `Uploader` was being updated) is fixed in `src/shell/mod.rs`: `refresh_tray` and `set_upload_problem` defer `tray::retranslate`.
- Left for a person: the last box. The real-window check on Linux could not be captured: the driver has no screenshot on this platform, and on the shared desktop another window covered the app. The app started and took the driver's `appearance light`/`dark` commands without errors, but colours and 1366 × 768 label fit were not seen. Check light and dark, both languages, the wizard status line, the Photo Intake stepper and warning text contrast, and that the app follows the Windows theme on the office PC.
- **Windows check, 2026-12-25:** the maintainer confirmed on the office PC that the app follows the Windows theme. Still open: colours and label fit in both themes and both languages at 1366 × 768.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Seen in dark and light (driver `appearance`), Indonesian and English (switched in Pengaturan, applied without a restart): Perlu Perhatian, Foto Masuk with a review open, Pengiriman, Penerimaan Barang, and all five Pengaturan sections. Nothing unreadable in either theme; findings on clipping and wording are on ticket 01.
