# 04: Unplaced Photos

**What to build:** The window lists every Unplaced Photo with a plain reason, so staff can move it into a valid Delivery Folder. Unplaced Photos are never uploaded. Files that aren't photos are ignored entirely. Staff also get a warning when a Customer folder name differs from an existing Customer Post only by case or spacing, so they don't create a duplicate Customer Post by accident.

**Blocked by:** 03

**Status:** done

- [x] Unplaced reasons are reported for each of these: a photo at the root of the Proof Folder; a photo directly in a Customer folder; a photo in a folder that isn't `YYYY-MM-DD`; an impossible date (e.g. 2026-02-30); a date after today in the company's timezone; a photo nested deeper than a Delivery Folder; a Customer name longer than Discord's post-title limit
- [x] Unplaced Photos are never uploaded, which the engine tests check against the fake
- [x] Videos, documents, hidden files and OS thumbnail files (`Thumbs.db`, `.DS_Store`, `desktop.ini`) are ignored, neither uploaded nor listed
- [x] Photo extensions are matched case-insensitively (`.JPG`, `.heic`)
- [x] A Customer folder that matches an existing Customer Post's title only ignoring case or whitespace gets a warning naming both; nothing is merged automatically
- [x] The window has an Unplaced Photos view listing the path and reason, refreshed after each scan
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Landed on `dev` in `11ada0f`. `proof_folder::scan` returns `FolderScan::unplaced_photos`, each an `UnplacedPhoto` with an `UnplacedReason` (root, Customer folder, invalid date format, impossible date, future date, too deep, Customer name too long). The Deliveries view lists them with translated `unplaced-reason-*` messages.
- **Verified:** `cargo test --test upload_engine` passed (28 tests); full `cargo test` passed (126 tests). The UI worker's focused tests and isolated rendered capture passed. A manual interactive UI capture on a real desktop was not performed; the rendered capture is the available UI evidence.
