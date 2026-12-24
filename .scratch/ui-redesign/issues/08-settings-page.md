# 08: Pengaturan page

**What to build:** A real Pengaturan page replaces re-running the wizard. It has sections for the Discord connection, folders, Photo Intake, language and startup, and about, each with its own Simpan, and it asks before leaving unsaved changes. The Discord section edits the connection directly and runs the setup checks before saving.

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] The Pengaturan page uses GPUI Kit `Settings` / `SettingPage` / `SettingGroup` with sections: Discord connection, folders (Proof Folder, Supplier Folder), Photo Intake (Photo Intake Folder and its settings, moved off the Foto Masuk page), language and startup, about
- [ ] Each section has its own Simpan; leaving a section with unsaved changes opens an `AlertDialog` with Simpan, Buang and Batal
- [ ] The Discord section edits bot token, server, Proof Forum and Supplier Proof Forum; Simpan runs the same token, server and permission checks as setup (`src/setup.rs`), for both forums, and saves nothing when a check fails
- [ ] The token stays in the OS credential store and is registered with `activity_log::redact`
- [ ] Folder validation (including the Supplier folder overlap check) runs on Simpan
- [ ] The unsaved-changes rule and the Discord check-then-save are unit-tested, the latter against the fake Proof Forum
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Live setup tests (`tests/setup_contract.rs`) pass if the Discord adapter changes
- [ ] Checked in the real window at 1366 × 768
