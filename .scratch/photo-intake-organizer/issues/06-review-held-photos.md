# 06: Review Held Photos

**What to build:** Staff can open a separate Review Held Photos menu, select photos from the Photo Holding Folder, and start a later Organization Session without manually moving them back into active intake.

**Blocked by:** 05: Duplicate and unresolved-photo handling.

**Status:** ready-for-human

- [ ] Review Held Photos is separate from the normal new-dump Organization Session view.
- [ ] The menu lists held photos and their reasons.
- [x] Staff can select a subset of held photos for a new Organization Session.
- [x] Selected photos remain in the holding folder until the later session is confirmed.
- [x] Confirmed held photos follow the same Customer/date/group confirmation rules as new intake.
- [x] Canceling or abandoning the held-photo session leaves selected photos recoverable in the holding folder.

## Comments

- `OrganizationSession::from_held` and `tests/photo_organizer.rs` cover subset selection, resume, confirmation, cancellation, and re-holding. Held photos stay in the Photo Holding Folder until confirmation.
- Photo Intake now has a separate Held Photos view that lists hold reasons. Verify on the office desktop that selected photos start a new session and are absent from normal intake scans.
