# 13: Verify and free space

**What to build:** Staff can reclaim disk space safely. "Free space" on a Delivery first checks through Discord that every photo's copy still exists. It then deletes only the verified local originals, and removes the Delivery Folder once it's empty. A separate "Verify" action checks every uploaded photo and turns any photo whose Discord copy is missing back into a Pending Photo, so it's uploaded again from the local copy. Nothing in Discord is ever deleted (ADR 0002).

**Blocked by:** 10

**Status:** ready-for-human

- [x] "Free space" verifies each photo's message and attachment through the Proof Forum port before deleting its local original; an unverified photo is kept and reported
- [x] The Delivery Folder is removed only when it's empty; a Customer or Supplier folder is never removed
- [x] Freeing space asks for confirmation and states how many photos and how much space will be freed
- [x] "Verify" turns photos with a missing Discord copy, but a local copy, back into Pending Photos, and the next pass uploads them again
- [x] Deleting local files or folders outside the app never causes any Discord deletion or edit
- [x] Engine tests against the fake (including a "lost" message) cover all of the above
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Engine: `UploadEngine::free_space_preview`, `UploadEngine::verify` and `UploadEngine::free_space` in `src/upload_engine/free_space.rs`; ledger lookups `UploadLedger::upload_records_in` and `UploadLedger::forget_uploads` in `src/upload_ledger.rs`. No schema change. A photo counts as verified when `ProofForum::fetch_message` returns its message and the message still holds the recorded attachment id; a deleted message, or one edited to drop the attachment, is "missing". Missing photos (in Verify and in Free space) have their ledger entries forgotten, so they're Pending Photos and the next pass re-uploads them. Any Discord error stops before anything is deleted or demoted. While a Customer needs identity attention, both actions refuse.
- Safety: each verified file is re-read and its SHA-256 compared with the ledger right before `fs::remove_file`; only plain files directly inside `<Proof Folder>/<Customer>/<YYYY-MM-DD>/` are deleted, and nothing if the Customer or Delivery Folder is a link. Folders are removed with a non-recursive `fs::remove_dir`, only when nothing at all (hidden files included) is left.
- Customer and Supplier folders: Free space never removes one, even when it is empty (maintainer decision). The folder keeps its `.metadata` identity marker (`src/customer_identity.rs`), so the next Delivery goes to the same post with no "missing marker" or "missing folder" warning and the folder name stays visible to staff. Supplier folders get the same marker rules in `.scratch/photo-intake-organizer/issues/10-supplier-folder-identity.md`. Documented in the module docs of `src/upload_engine/free_space.rs`; covered by `the_customer_folder_and_its_identity_marker_stay_for_the_next_delivery` and `supplier_receipts_verify_and_free_space_in_their_own_archive` in `tests/free_space.rs`.
- Supplier Receipts get the same actions: the detail view is shared, and the supplier engine checks its own `UploadNamespace::Supplier` entries and `supplier_posts` through the supplier engine's forum (`tests/free_space.rs`, `supplier_receipts_verify_and_free_space_in_their_own_archive`).
- UI: a self-contained section `FreeSpaceView` (`src/deliveries/free_space_view.rs`) added to `DeliveryDetailView` via `with_free_space`; confirmation states the photo count and size from `free_space_preview`. Strings under `free-space-*` in both catalogs.
- Left for a person: check the section in the real window (both languages, Customer and Supplier detail views), and on the office Windows PC that a photo open in another program is kept and reported (`KeptReason::NotDeleted`) and that a removed Delivery Folder disappears in Explorer. Not run against live Discord: the adapter wasn't changed.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - Customer detail page: "Periksa salinan di Discord" reports "2 foto aman di Discord. Tidak ada yang hilang."; "Kosongkan ruang…" asks "Hapus 2 foto (58 KB) dari komputer ini?", then deletes them, reports "2 foto dihapus, 58 KB dikosongkan. Folder sudah kosong dan telah dihapus.", and the Delivery Folder is gone from disk.
  - Not checked: English, the Supplier detail page (the test server has no Supplier forum), a missing Discord copy, and the Windows cases above.
