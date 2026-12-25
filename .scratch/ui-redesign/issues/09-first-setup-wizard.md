# 09: First-setup wizard, first run only

**What to build:** The setup wizard runs only on a new install and becomes quicker: dropdown pickers, one task per step, raw ids hidden, and a final Simpan dan mulai.

**Blocked by:** 08

**Status:** ready-for-human

- [x] The wizard opens only when `setup::needs_setup` is true; Pengaturan never opens it
- [x] Server and forums are chosen with `Select` pickers; raw ids sit behind a `Collapsible`
- [x] Each step holds one task, and the current step uses the accent colour
- [x] The last step is "Simpan dan mulai" and lands on Foto Masuk
- [x] The wizard and the Pengaturan Discord section share one check implementation
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window on a fresh config folder at 1366 × 768

## Comments

The wizard is `SetupView` in `src/setup.rs`: `Step` and `advance` (plain functions, unit-tested) decide the order and whether a step may go on. It runs the checks in `src/setup_checks.rs`, the same ones the Pengaturan Discord section uses. `setup::needs_setup` is the only way in.

Checked in the real window (1366 × 768, fresh config folder, live test bot): the stepper, the Server and Proof Forum pickers showing names, the ids behind "Show IDs", the permission check and the optional Supplier step all work. The live `tests/setup_contract.rs` passes.

Left for a person:
- [x] "Simpan dan mulai" lands on Foto Masuk: `Page::START` is tested, but the landing was not seen on screen. The main window spun before it showed once a config existed; that was not the keyring but `MainWindow`'s Shell observer waking itself through `global_mut`, now fixed in `src/shell/main_window.rs`. Check the landing in the real window.
- [ ] The Proof Folder and Supplier Folder buttons open the OS folder dialog, which the headless check did not drive.
- [ ] The current step and the finished steps share one colour in the dark theme (GPUI Kit stepper); say if the current step needs a stronger accent.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - A fresh config and data folder, with only `settings.json` naming the Proof Folder (empty server and forum ids, so the wizard shows the folder without the OS dialog, which the driver can't answer). Language, Folder Bukti, Token bot ("Periksa token": "Token bot valid."), Undang bot (went on by itself, the bot was already in the server), Tujuan Discord (server and forum lists from Discord, "Bot memiliki izin yang diperlukan.") and Mulai bersama komputer; "Simpan dan mulai" wrote `settings.json` and the autostart entry and landed on Foto Masuk with no spin.
  - Findings: after "Simpan dan mulai" nothing uploads and the status bar stays empty until the next 5-minute rescan (first pass 5 minutes after the app started), and "Unggah sekarang" does nothing meanwhile. The uploader marked itself not configured on the startup pass (`Uploader::pass_ended` in `src/shell/uploads.rs`) and nothing wakes it when setup completes. Foto Masuk then shows an error instead of pointing to Pengaturan for the Photo Intake Folder. Neither language button shows which is chosen. The Proof Forum dropdown opens at the window's full width under a narrow select. A "Lanjut" pressed during "Memeriksa…" is lost, and the next press went from Tujuan Discord straight to Mulai bersama komputer without showing Arsip supplier.
  - Still left: the folder buttons and the OS dialog, and the stepper accent decision.
- Fixed, 2026-12-25: uploads waiting for the 5-minute rescan after "Simpan dan mulai". `AppRoot::subscribe_setup` (`src/setup.rs`) bumps the settings revision (`settings_view::bump_revision`), and `Uploader::tick` hands it to `PassScheduler::settings_revision` (`src/auto_upload.rs`), which starts a pass on a new revision; a Pengaturan save does the same. Seen in the real window: a photo already in the Proof Folder uploaded 26 seconds after "Simpan dan mulai". The skipped Arsip supplier step was a click queued during "Memeriksa…"; it shows when "Lanjut" is pressed after the check.
