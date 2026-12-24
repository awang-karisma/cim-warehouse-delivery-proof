# 08: Pengaturan page

**What to build:** A real Pengaturan page replaces re-running the wizard. It has sections for the Discord connection, folders, Photo Intake, language and startup, and about, each with its own Simpan, and it asks before leaving unsaved changes. The Discord section edits the connection directly and runs the setup checks before saving.

**Blocked by:** 04

**Status:** ready-for-human

- [x] The Pengaturan page uses GPUI Kit `Settings` / `SettingPage` / `SettingGroup` with sections: Discord connection, folders (Proof Folder, Supplier Folder), Photo Intake (Photo Intake Folder and its settings, moved off the Foto Masuk page), language and startup, about
- [x] Each section has its own Simpan; leaving a section with unsaved changes opens an `AlertDialog` with Simpan, Buang and Batal
- [x] The Discord section edits bot token, server, Proof Forum and Supplier Proof Forum; Simpan runs the same token, server and permission checks as setup (`src/setup.rs`), for both forums, and saves nothing when a check fails
- [x] The token stays in the OS credential store and is registered with `activity_log::redact`
- [x] Folder validation (including the Supplier folder overlap check) runs on Simpan
- [x] The unsaved-changes rule and the Discord check-then-save are unit-tested, the latter against the fake Proof Forum
- [x] Every new piece of UI text exists in both catalogs
- [x] Live setup tests (`tests/setup_contract.rs`) pass if the Discord adapter changes
- [x] Checked in the real window at 1366 × 768

## Comments

Pengaturan is `SettingsView` in `src/settings_view.rs`; `MainWindow` in `src/shell/main_window.rs` shows it without the page scroll, since it scrolls its own sections. The unsaved-changes rule is `settings_view::rules` (`Draft`, `Navigator`) and its tests. The checks are in `src/setup_checks.rs`, shared by the wizard (`SetupView::check_token`, `SetupView::save`) and the Discord section (`save_discord_connection`, tested against `FakeProofForum`, which now also implements `SetupForum`).

- The Supplier Folder (section Folder) and the Supplier Proof Forum (section Koneksi Discord) are saved separately, so `settings.json` may hold one half of `supplier` while the archive is being set up. `Settings::supplier_archive` is the archive only once both are set; `supplier_upload_engine` and `SupplierView` use it. Penerimaan Barang still reads the settings once, at start: after the archive is completed in Pengaturan it shows up on the next start.
- The question is asked when moving between sections of Pengaturan. Leaving Pengaturan through the main sidebar keeps the edits (the view stays alive) but does not ask.
- The Discord section's Simpan makes about seven Discord calls (token, servers, forums, permissions in both forums); on the Linux check it took 10 to 20 seconds, with "Memeriksa koneksi Discord…" shown meanwhile.
- `tests/setup_contract.rs` passes live. The Discord adapter itself is unchanged, so `tests/proof_forum_contract.rs` was not run and left no posts.
- Checked in the real window on Linux at 1366 × 768, dark theme, both languages: all five sections, a dirty section asking with Batal (stays), Buang (discards and goes on) and Simpan (checks, saves, goes on), a failed check (the same forum twice) saving nothing, and Foto Masuk without its folder block. The token came from a local, uncommitted stand-in for the credential store, and the folder pickers were not opened.

Left for the maintainer, on the office Windows PC: Simpan in Koneksi Discord writing the token to the Windows credential store, the folder pickers in Folder and Foto Masuk, and Mulai bersama komputer switching the Run key.
