# 07: Customer rename and identity-conflict workflow

**What to build:** Linked Customer folder renames and marker problems become actionable notices. Staff can explicitly update the Discord Customer Post title or keep the Discord name, restore an accidentally deleted marker, and resolve duplicate or conflicting Customer identities.

**Blocked by:** 01: Stable Customer identity and marker migration; 04: Review and confirm an Organization Session.

**Status:** ready-for-human

- [x] A rename is detected only for a Customer folder already linked to an uploaded Discord Customer Post.
- [x] New or never-uploaded Customer folders do not produce rename notices.
- [x] The notice shows the old and new folder names and offers Update Discord Customer Post or Keep Discord Name.
- [x] The marker's stored folder name changes only after the staff decision is resolved.
- [x] Updating the Discord Customer Post title keeps it mirrored to the current local folder name.
- [x] Keeping the Discord name leaves the mismatch visible for later handling.
- [x] Missing or altered markers offer restoration from the stored identity.
- [x] Two folders with the same Discord Post ID produce an identity conflict and do not silently upload.
- [x] Customer-name similarity warnings require explicit link-existing or create-new handling.
- [ ] Notices persist in-app and produce tray/OS notifications when available.

## Comments

- `UploadEngine::scan_identity_attention` checks identity and name warnings without hashing photos or writing to Discord. The shell runs it during hidden startup and background refresh, combines it with organizer attention in the tray, and retains existing warnings when lookup fails. Core rename and conflict operations are covered through the fake Proof Forum and ledger.
- On the office desktop, verify the old/new name notice, both rename choices, the retained mismatch, marker restoration, and explicit similar-name decisions in Deliveries. Verify tray attention from hidden startup and actual OS notification delivery. The live Proof Forum and setup contracts passed; they do not verify the desktop workflow.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Renaming a Customer folder stopped uploads ("Selesaikan peringatan identitas Pelanggan sebelum mengunggah.") and Perlu Perhatian showed "Folder Pelanggan berubah dari … menjadi …" with "Perbarui Post Pelanggan Discord" and "Pertahankan nama Discord".
  - Perbarui renamed the Discord thread (read back through the API) and uploads went on. Pertahankan kept the Discord name, uploads went on, and the notice stayed with "Nama Discord dipertahankan. Perbarui Post Discord bila sudah siap.", outside the Badge count.
  - Deleting `.metadata` gave "penanda identitas Pelanggan hilang", altering its `post_id` gave "penanda identitas Pelanggan telah diubah"; "Pulihkan penanda" wrote back a file identical to the original both times.
  - Not checked: tray/OS notifications for these notices.
  - Findings: an open Perlu Perhatian page and its Badge don't update when a notice appears or is resolved; they change only after leaving the page and coming back, so "Terapkan" looks like it did nothing. A missing or altered marker is noticed at the next upload pass (up to 5 minutes, or "Unggah sekarang"), not when the file changes. After the rename, the first message in the Discord post still says the old Customer name (only the thread title changes). `delivery_staff` (and likely `delivery_couriers`) is keyed by the folder name, so after a rename Pengiriman shows "—" for the renamed Delivery's Responsible Staff, though the Discord label still has it; the label edits after a rename are logged under the old name and repeat on later passes with unchanged text.
- Fixed, 2026-12-25: Responsible Staff and Courier lost on a folder rename, and the label edits it caused. The identity scan (`src/folder_identity.rs`, `move_delivery_details`) moves `delivery_staff` and `delivery_couriers` rows to the new folder name when it first sees a linked folder under a new name; `deliveries_with_stale_labels` (`src/upload_ledger.rs`) ignores a `customer_posts` name the post is no longer linked by, which made labels lose and regain the names on alternate passes; `migrations/0009_renamed_delivery_details.sql` moves names an earlier rename left behind. Tests in `tests/delivery_details.rs`. Seen in the real window: the renamed Deliveries show their Responsible Staff again and passes edit no labels. Correction to the comment above: the renamed post gets a new message with the new name; its first message keeps the old one.
