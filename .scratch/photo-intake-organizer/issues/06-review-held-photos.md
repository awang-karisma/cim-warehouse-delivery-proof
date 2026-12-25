# 06: Review Held Photos

**What to build:** Staff can open a separate Review Held Photos menu, select photos from the Photo Holding Folder, and start a later Organization Session without manually moving them back into active intake.

**Blocked by:** 05: Duplicate and unresolved-photo handling.

**Status:** done

- [x] Review Held Photos is separate from the normal new-dump Organization Session view.
- [x] The menu lists held photos and their reasons.
- [x] Staff can select a subset of held photos for a new Organization Session.
- [x] Selected photos remain in the holding folder until the later session is confirmed.
- [x] Confirmed held photos follow the same Customer/date/group confirmation rules as new intake.
- [x] Canceling or abandoning the held-photo session leaves selected photos recoverable in the holding folder.

## Comments

- `OrganizationSession::from_held` and `tests/photo_organizer.rs` cover subset selection, resume, confirmation, cancellation, and re-holding. Held photos stay in the Photo Holding Folder until confirmation.
- Photo Intake now has a separate Held Photos view that lists hold reasons. Verify on the office desktop that selected photos start a new session and are absent from normal intake scans.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Foto Ditahan is its own view; it lists the held photo with its reason ("Pelanggan tidak diketahui"). "Tinjau foto terpilih" opens a review of just that photo with its HEIC thumbnail from the Photo Holding Folder; "Batalkan sesi" leaves it held.
  - Finding: each held photo is a full-width button labelled "☐: <absolute path> (<reason>)", a text checkbox glyph and the whole path rather than a checkbox and the file name.
