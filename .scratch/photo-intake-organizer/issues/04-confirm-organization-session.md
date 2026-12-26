# 04: Review and confirm an Organization Session

**What to build:** Staff can review suggested Photo Review Groups, assign Customers and one Responsible Staff member, split/merge/reassign groups, resolve warnings, and confirm photos into the existing `<Customer>/<YYYY-MM-DD>/` Delivery Folder layout. Unconfirmed photos remain in intake.

**Blocked by:** 01: Stable Customer identity and marker migration; 03: Timestamp-based Photo Review Groups.

**Status:** ready-for-human

- [x] Staff can assign an existing Customer or explicitly create a new Customer.
- [x] Similar Customer names produce a warning and require an explicit link-existing or create-new choice.
- [x] Staff can assign one Responsible Staff member to the Organization Session and override it per Delivery.
- [x] Staff can split groups, merge adjacent groups, and move individual photos between groups.
- [x] A group cannot finalize without a Customer and Delivery Date.
- [x] Groups assigned to the same Customer and Delivery Date merge into one Delivery Folder.
- [x] Confirmed photos move with their original filenames and bytes into `<Customer>/<YYYY-MM-DD>/`.
- [x] Canceling leaves all unconfirmed photos untouched in the intake workflow.
- [ ] A failed move stays visible and retryable rather than being reported as complete.
- [x] Confirmation creates or updates the Customer marker only when a Discord Customer Post identity exists.

## Comments

- `OrganizationSession` checks the Proof Forum for Customer Post titles, supports explicit Post ID selection and create-new decisions, and blocks conflicting assignments before moving photos. It also requires explicit date acknowledgement for metadata warnings and exposes a final-review summary. These behaviors are covered in `tests/photo_organizer.rs`.
- The Photo Intake workspace separates session editing from read-only final review. Verify the workflow end to end on the office desktop: edit groups, choose or create Customers including similar-name choices, assign session staff and overrides, resolve date warnings, review the summary, confirm, and retry failed moves. Check that cancellation leaves unconfirmed photos untouched.
- On Windows, verify case-colliding filenames cannot overwrite an existing photo and that the failed move stays visible and retryable.
- Since that comment, the Photo Intake workspace walks staff through three steps (Review groups → Resolve warnings → Final review), with a per-group summary of Customer, Delivery Date and Responsible Staff and a list of blockers (`src/photo_organizer_view.rs`, `intake-step-*` and `intake-group-*` keys). The office desktop check above should follow those steps.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Picking an existing Customer and creating a new one from the Customer `Combobox` footer both work. A new Customer is created in Discord on the first upload, and the post title matched the typed name.
  - "BK-TEST-GUI PuskesmasUbung" (same as an existing post once case and spaces are ignored) showed the similar-names warning and a "Hubungkan ke Pos Pelanggan yang ada" button; final review blocked "Pos Pelanggan sudah terhubung dengan Pelanggan lain." while that post already belonged to another folder. A one-letter typo ("Ubng") is not similar by design (`normalize_customer` only drops case and whitespace).
  - "Staf untuk semua grup" filled every group; a per-group override (a name typed new through the footer) stuck, and the Discord label read back as "Penanggung jawab: Budi Santoso".
  - Merge, split (the new second half is selected and keeps the Customer) and move through "Pindahkan ke ▾" (the target group is selected) all worked. Two groups with the same Customer and date went into one Delivery Folder.
  - Confirm moved every photo: Delivery Folders, the copy to the duplicates folder, the held group to the Photo Holding Folder; then 21 photos uploaded in 4 messages, the HEIC as a JPEG.
  - Not checked: a failed move (needs a folder the app can't write to).
  - Findings: after "Hubungkan ke Pos Pelanggan yang ada" nothing on screen changes (the warning stays, the button shows no chosen state); only the final review shows the linked post id. A group's tag says Siap while a similar-names or "Periksa tanggal" warning is still shown. The checkbox on a thumbnail doesn't react to a click (clicking the photo does). The photo tooltip shows the time as ISO ("2026-12-23T16:31:00"), and the final review lists dates as ISO too. The `DatePicker` calendar shows English month and day names in the Indonesian UI. Creating a Customer refreshes the catalog and the whole review is replaced by "Sedang memproses Forum Bukti dan berkas lokal…" with the steps back on 1 for a few seconds; the edits come back afterwards.
- Windows check, 2026-12-26: with groups assigned and other photos held, confirm moved the assigned photos but every held photo failed with an OS error and stayed in the Photo Intake Folder. Cause: `reject_redirected_ancestors` in `src/photo_organizer.rs` stat-ed the bare verbatim prefix `\\?\C:` (the volume device, not its root folder) of the canonical holding path that `quarantine_destination` builds. That is the same class of bug as the drive-prefix fix in `prospective_path`. Customer moves only pass configured paths, so they were unaffected; duplicates go through the same function and would have failed too. Fixed by skipping the prefix component; covered by `holds_photos_beside_an_assigned_group_in_a_canonical_holding_folder` in `tests/photo_organizer.rs`, which can only go red on Windows (CI runs tests on Linux only). Left for the maintainer: repeat the assign-and-hold confirm on the office Windows PC, with a duplicate photo in the intake.
