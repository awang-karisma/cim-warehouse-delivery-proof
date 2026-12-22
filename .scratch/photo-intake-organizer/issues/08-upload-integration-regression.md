# 08: Existing upload integration and duplicate-proof regression

**What to build:** Confirmed Delivery Folders produced by the organizer flow through the existing upload engine without re-uploading photos already recorded in the ledger. Existing Customer Posts, historical upload records, HEIC preparation, and upload failure behavior remain intact.

**Blocked by:** 01: Stable Customer identity and marker migration; 04: Review and confirm an Organization Session; 05: Duplicate and unresolved-photo handling.

**Status:** done

- [x] A confirmed organized photo uploads to the correct stable Customer Post and Delivery Date label.
- [x] A photo moved or renamed locally does not re-upload when its stable Customer/date/hash identity is already recorded.
- [x] Exact duplicates retained by the organizer do not create duplicate Discord attachments.
- [x] Existing uploaded records migrated from Customer names remain recognized.
- [x] Unresolved and duplicate-quarantined photos never reach the upload engine.
- [x] A failed upload leaves the affected photo Pending and retryable.
- [x] Existing HEIC conversion, ledger confirmation, and fake ProofForum contracts remain passing.

## Comments

- Worker CI passed. `tests/photo_organizer.rs` covers the organizer-to-upload scenarios with the fake ProofForum and real ledger; existing upload tests cover HEIC and related contracts. The organizer spec does not require live Discord credentials for these tests.
