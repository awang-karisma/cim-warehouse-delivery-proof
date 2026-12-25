# 01: Every text in Indonesian

**What to build:** Every UI text has a proper Indonesian version: the Supplier block that is still English in `locales/id.ftl`, the bot token placeholder, the agreed names (Penerimaan Barang for the Supplier workspace, Perlu Perhatian, Foto yang belum ditempatkan) and the OK/Cancel and placeholder texts passed to GPUI Kit dialogs and pickers. Labels posted to Discord don't change.

**Blocked by:** None (can start immediately).

**Status:** ready-for-human

- [x] Every key in `locales/en.ftl` has a real Indonesian text in `locales/id.ftl`; no English sentences are left there (research §1.8 lists the Supplier block)
- [x] The Supplier workspace is called "Penerimaan Barang", Attention Items "Perlu Perhatian" and Unplaced Photos "Foto yang belum ditempatkan", as in `GLOSSARY.md`
- [x] The bot token field's placeholder comes from the catalogs instead of being hard-coded English (`src/setup.rs`)
- [x] GPUI Kit dialogs and pickers the app opens get explicit Indonesian texts for their buttons and placeholders; the calendar's English month names are accepted
- [x] A test fails when a key exists in one catalog but not the other, or when an `id.ftl` value is identical to its English value (allow-list for names such as Discord)
- [ ] Checked in the real window in Indonesian at 1366 × 768 that no text is cut off

## Comments

- The Supplier block in `locales/id.ftl` is translated; "Penerimaan Barang", "Perlu Perhatian" (new key `attention-heading`, not used by a view yet) and "Foto yang belum ditempatkan" are in place. The bot token placeholder is the key `setup-token-placeholder`.
- The app opens no GPUI Kit dialog today. The only dialog texts are the native folder pickers and the close-to-tray prompt, which already take their texts from the catalogs (`setup-folder-picker`, `supplier-folder-picker`, `intake-attention-ok`). The date filter's `placeholder` also comes from the catalogs. GPUI Kit has no `id` locale, so the calendar keeps its English month names (accepted). Whoever opens the first GPUI Kit dialog or picker passes its OK/Cancel and placeholder texts from new catalog keys.
- `tests/catalogs.rs` checks that both catalogs have the same keys and that no `id.ftl` value equals its English value, except the keys in `SAME_IN_BOTH_LANGUAGES`.
- Left for a person: the last box. A debug build with the `driver` feature panics at startup on Linux, inside `shell::tray::tooltip` -> `shell::uploads::any_running` (the `Uploader` entity is read while it is being updated), before any window opens, so nothing could be checked at 1366 x 768. The main window also needs a real token in the OS credential store. Check the Penerimaan Barang page and the Settings page in Indonesian on the office PC.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - Seen: Perlu Perhatian, Foto Masuk (before a scan), Pengiriman table and detail, Pengaturan → Koneksi Discord, the status bar and the stopped-upload banner. Nothing else cut off.
  - Still cut off: long Customer names in the Pengiriman table (clipped with no ellipsis, see 02), so the box stays open.
  - Not seen yet: Penerimaan Barang, the rest of Pengaturan, the Photo Intake review steps (the screen locked during the check).
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Still open: Customer names in the Pengiriman table clip mid-letter, in both themes.
  - Other wording found: Foto Masuk on a fresh setup says "Tidak dapat memulai sesi pengelompokan: Photo Intake Folder is not configured" (an untranslated error); the setup wizard step is "Arsip supplier (opsional)" where the rest of the app says Pemasok; the `DatePicker` calendar shows English month and day names; dates in the final review and the photo tooltip are ISO; in English, "Duplicates folder" is the only folder label not in Title Case.
