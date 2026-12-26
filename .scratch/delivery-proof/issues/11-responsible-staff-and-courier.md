# 11: Responsible Staff and Courier

**What to build:** In the Delivery detail view, staff set or change the Responsible Staff and, optionally, the Courier (e.g. "BSA"), picking from names used before or typing a new one. Both may be left empty; a missing name never blocks an upload. Once set, they appear under the Delivery Date in the Delivery's Discord messages. If set after upload, every message of that Delivery is edited in place.

**Blocked by:** 10

**Status:** ready-for-human

- [x] Responsible Staff and Courier are stored per Delivery (Customer and Delivery Date) in the app's data, not in the Proof Folder
- [x] The message label is the Indonesian Delivery Date on the first line, then Responsible Staff and Courier lines only when set; the labels themselves stay Indonesian whatever the UI language
- [x] Changing either after upload edits the labels of all that Delivery's messages through the Proof Forum port; new messages for the Delivery use the current values
- [x] The name pickers offer previously used names
- [x] Engine tests against the fake cover setting the names before upload, after upload, clearing them, and a Delivery split across several messages
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Partly prepared by the Photo Intake Organizer: migration `0003_delivery_staff.sql` stores Responsible Staff per Customer and Delivery Date in the app database (`UploadLedger::delivery_staff` and `set_delivery_staff` in `src/upload_ledger.rs`), and an Organization Session writes it on confirmation. Nothing reads it for message labels yet; there's no Courier, no detail-view editor and no name picker. Reuse that table and add Courier in a new migration rather than starting a second store.

- Implemented. Storage: Responsible Staff stays in `delivery_staff`; migration `0007_delivery_courier.sql` adds `delivery_couriers` (same key: Customer and Delivery Date) and `message_details`, which records the names each posted message's label shows (a message with no row shows neither, as every message posted before this change). Ledger: `UploadLedger::delivery_details`, `set_delivery_details` (a `None` name clears it; the organizer's `set_delivery_staff` is unchanged and still never clears), `known_names`, `delivery_messages`, `record_message_details`, `deliveries_with_stale_labels` in `src/upload_ledger.rs`.
- Label: `upload_engine::message_label` gives the Indonesian Delivery Date, then `Penanggung jawab: <name>` and `Kurir: <name>` lines only when set; always Indonesian. `UploadEngine::upload_pass` builds each message's label from the current names and records them in `message_details`.
- Edits: `UploadEngine::set_delivery_details` trims the names (whitespace runs, newlines included, become one space; empty clears), stores them, then edits every message of the Delivery whose recorded names differ, through the new `ProofForum::edit_message` (fake in `src/proof_forum/fake.rs`, REST adapter in `src/proof_forum/discord.rs`). The names are kept when Discord refuses an edit; the error names the Delivery, and every successful upload pass afterwards edits what is still out of date (`UploadEngine::update_stale_labels`, failures only logged). A message deleted in Discord is skipped, never recreated. Because messages uploaded before this change have no `message_details` row, the first pass after upgrading edits the labels of already-uploaded Deliveries that the Photo Intake Organizer had given a Responsible Staff.
- Discord: editing in an archived Customer Post gets HTTP 400, code 50083 ("Thread is archived", seen on the live test server); the adapter then reopens the post (`PATCH /channels/<post>` with `archived: false`, which needs only Send Messages) and edits again. Covered by the contract suite (`editing_*` in `tests/proof_forum_contract.rs`, fake and live) and recorded-response tests in `tests/discord_adapter.rs`. No new bot permission.
- Supplier Receipts: no Responsible Staff or Courier. A Supplier engine's `set_delivery_details` returns `upload-error-supplier-details`, its labels stay the date alone, and the Supplier detail view has no editor.
- Detail view: `src/deliveries/details_editor.rs` (`DeliveryDetailsEditor`), added to Customer Deliveries by `DeliveryDetailView::add_details_editor`. It has two text fields, each with buttons for the names used before (`UploadEngine::known_names`, filtered by what is typed, up to 8), and a save button. Engine tests: `tests/delivery_details.rs`.
- Left for a person: check the editor in the real window (load, pick a name, save, the saved and error states, both languages) and on the office Windows PC. Nobody has driven the window yet. The live test run also left `bk-test-…` Customer Posts in the test server's Proof Forum, which need tidying.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - In a Delivery's detail page, typing "Budi Santoso" and "BSA" and clicking "Simpan nama" shows "Tersimpan." and edits the Discord message in place to "21 Desember 2026\nPenanggung jawab: Budi Santoso\nKurir: BSA" (read back from Discord; both attachments kept).
  - Not checked: name suggestions, the error state, English, the office Windows PC.
