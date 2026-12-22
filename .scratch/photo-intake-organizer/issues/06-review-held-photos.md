# 06: Review Held Photos

**What to build:** Staff can open a separate Review Held Photos menu, select photos from the Photo Holding Folder, and start a later Organization Session without manually moving them back into active intake.

**Blocked by:** 05: Duplicate and unresolved-photo handling.

**Status:** ready-for-agent

- [ ] Review Held Photos is separate from the normal new-dump Organization Session view.
- [ ] The menu lists held photos and their reasons.
- [x] Staff can select a subset of held photos for a new Organization Session.
- [x] Selected photos remain in the holding folder until the later session is confirmed.
- [x] Confirmed held photos follow the same Customer/date/group confirmation rules as new intake.
- [x] Canceling or abandoning the held-photo session leaves selected photos recoverable in the holding folder.

## Comments

- Service coverage verifies subset selection, confirmation, cancellation, and re-holding. A separate Review Held Photos UI remains to be completed; the existing held-photo controls do not establish the separate-view criterion.
- UI tests and desktop verification of the menu, listed reasons, and selection are deferred until the user-requested UI redesign.
