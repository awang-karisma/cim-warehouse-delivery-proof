# 11: Responsible Staff and Courier

**What to build:** In the Delivery detail view, staff set or change the Responsible Staff and, optionally, the Courier (e.g. "BSA"), picking from names used before or typing a new one. Both may be left empty; a missing name never blocks an upload. Once set, they appear under the Delivery Date in the Delivery's Discord messages. If set after upload, every message of that Delivery is edited in place.

**Blocked by:** 10

**Status:** ready-for-agent

- [ ] Responsible Staff and Courier are stored per Delivery (Customer and Delivery Date) in the app's data, not in the Proof Folder
- [ ] The message label is the Indonesian Delivery Date on the first line, then Responsible Staff and Courier lines only when set; the labels themselves stay Indonesian whatever the UI language
- [ ] Changing either after upload edits the labels of all that Delivery's messages through the Proof Forum port; new messages for the Delivery use the current values
- [ ] The name pickers offer previously used names
- [ ] Engine tests against the fake cover setting the names before upload, after upload, clearing them, and a Delivery split across several messages
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Partly prepared by the Photo Intake Organizer: migration `0003_delivery_staff.sql` stores Responsible Staff per Customer and Delivery Date in the app database (`UploadLedger::delivery_staff` and `set_delivery_staff` in `src/upload_ledger.rs`), and an Organization Session writes it on confirmation. Nothing reads it for message labels yet; there's no Courier, no detail-view editor and no name picker. Reuse that table and add Courier in a new migration rather than starting a second store.
