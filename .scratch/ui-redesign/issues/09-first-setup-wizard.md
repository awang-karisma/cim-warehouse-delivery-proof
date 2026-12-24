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
- [ ] Checked in the real window on a fresh config folder at 1366 × 768

## Comments

The wizard is `SetupView` in `src/setup.rs`: `Step` and `advance` (plain functions, unit-tested) decide the order and whether a step may go on. It runs the checks in `src/setup_checks.rs`, the same ones the Pengaturan Discord section uses. `setup::needs_setup` is the only way in.

Checked in the real window (1366 × 768, fresh config folder, live test bot): the stepper, the Server and Proof Forum pickers showing names, the ids behind "Show IDs", the permission check and the optional Supplier step all work. The live `tests/setup_contract.rs` passes.

Left for a person:
- [ ] "Simpan dan mulai" lands on Foto Masuk: `Page::START` is tested, but the landing was not seen on screen. The main window spun before it showed once a config existed; that was not the keyring but `MainWindow`'s Shell observer waking itself through `global_mut`, now fixed in `src/shell/main_window.rs`. Check the landing in the real window.
- [ ] The Proof Folder and Supplier Folder buttons open the OS folder dialog, which the headless check did not drive.
- [ ] The current step and the finished steps share one colour in the dark theme (GPUI Kit stepper); say if the current step needs a stronger accent.
