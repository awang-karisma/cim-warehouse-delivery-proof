# 01: Every text in Indonesian

**What to build:** Every UI text has a proper Indonesian version: the Supplier block that is still English in `locales/id.ftl`, the bot token placeholder, the agreed names (Penerimaan Barang for the Supplier workspace, Perlu Perhatian, Foto yang belum ditempatkan) and the OK/Cancel and placeholder texts passed to GPUI Kit dialogs and pickers. Labels posted to Discord don't change.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Every key in `locales/en.ftl` has a real Indonesian text in `locales/id.ftl`; no English sentences are left there (research §1.8 lists the Supplier block)
- [ ] The Supplier workspace is called "Penerimaan Barang", Attention Items "Perlu Perhatian" and Unplaced Photos "Foto yang belum ditempatkan", as in `GLOSSARY.md`
- [ ] The bot token field's placeholder comes from the catalogs instead of being hard-coded English (`src/setup.rs`)
- [ ] GPUI Kit dialogs and pickers the app opens get explicit Indonesian texts for their buttons and placeholders; the calendar's English month names are accepted
- [ ] A test fails when a key exists in one catalog but not the other, or when an `id.ftl` value is identical to its English value (allow-list for names such as Discord)
- [ ] Checked in the real window in Indonesian at 1366 × 768 that no text is cut off
