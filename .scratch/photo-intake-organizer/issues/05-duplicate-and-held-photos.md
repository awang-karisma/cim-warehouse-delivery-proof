# 05: Duplicate and unresolved-photo handling

**What to build:** The organizer safely separates exact duplicates and photos staff cannot place. Duplicates move to the configured Duplicates folder; unresolved photos move with explicit reasons to the configured Photo Holding Folder. The active Photo Intake Folder is clean after the session without deleting source photos.

**Blocked by:** 04: Review and confirm an Organization Session.

**Status:** ready-for-human

- [x] Exact byte duplicates are detected before Customer assignment.
- [x] The first deterministic copy is retained and later copies move to Duplicates.
- [ ] Duplicate results identify the retained photo and the matching reason.
- [x] Unresolved photos move to Photo Holding with reasons such as missing date, filename/EXIF conflict, unknown Customer, or manual hold.
- [x] Original filenames and bytes are preserved during quarantine moves.
- [ ] A failed quarantine move remains visible and retryable.
- [ ] Persistent in-app notices report unresolved photos and move failures.
- [ ] Tray/OS notifications are emitted when available, with a modal fallback only when those notification channels are unavailable.

## Comments

- The organizer persists held photos and reasons, and failed quarantine moves remain retryable after restart. Shell attention includes held photos, unresolved drafts, and duplicate-only drafts. Notification delivery and modal fallback policy are implemented and covered by logic tests in `src/shell/attention.rs`.
- Duplicate results show which photo was retained and identify the exact SHA-256 match. Verify on the office desktop that duplicate results, unresolved photos and retryable move failures are visible, including after reopening the app where applicable.
- Manually verify tray attention and actual OS notification delivery, including modal fallback when no other channel is available. Automated policy tests do not verify desktop delivery.
