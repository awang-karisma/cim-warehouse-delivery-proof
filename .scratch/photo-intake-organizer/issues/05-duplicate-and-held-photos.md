# 05: Duplicate and unresolved-photo handling

**What to build:** The organizer safely separates exact duplicates and photos staff cannot place. Duplicates move to the configured Duplicates folder; unresolved photos move with explicit reasons to the configured Photo Holding Folder. The active Photo Intake Folder is clean after the session without deleting source photos.

**Blocked by:** 04: Review and confirm an Organization Session.

**Status:** ready-for-agent

- [x] Exact byte duplicates are detected before Customer assignment.
- [x] The first deterministic copy is retained and later copies move to Duplicates.
- [ ] Duplicate results identify the retained photo and the matching reason.
- [x] Unresolved photos move to Photo Holding with reasons such as missing date, filename/EXIF conflict, unknown Customer, or manual hold.
- [x] Original filenames and bytes are preserved during quarantine moves.
- [ ] A failed quarantine move remains visible and retryable.
- [ ] Persistent in-app notices report unresolved photos and move failures.
- [ ] Tray/OS notifications are emitted when available, with a modal fallback only when those notification channels are unavailable.

## Comments

- Duplicate results must display the matching reason, and the notification behavior needs to satisfy the available-channel and fallback requirement. Failed moves remain retryable in the service; their visible presentation and persistent in-app notices still need verification.
- UI tests are deferred until the user-requested UI redesign. Afterward, check duplicate and failure notices on the desktop, and manually verify actual OS notifications and the modal fallback when notification channels are unavailable.
