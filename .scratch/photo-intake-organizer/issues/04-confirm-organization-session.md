# 04: Review and confirm an Organization Session

**What to build:** Staff can review suggested Photo Review Groups, assign Customers and one Responsible Staff member, split/merge/reassign groups, resolve warnings, and confirm photos into the existing `<Customer>/<YYYY-MM-DD>/` Delivery Folder layout. Unconfirmed photos remain in intake.

**Blocked by:** 01: Stable Customer identity and marker migration; 03: Timestamp-based Photo Review Groups.

**Status:** ready-for-human

- [ ] Staff can assign an existing Customer or explicitly create a new Customer.
- [ ] Similar Customer names produce a warning and require an explicit link-existing or create-new choice.
- [ ] Staff can assign one Responsible Staff member to the Organization Session and override it per Delivery.
- [ ] Staff can split groups, merge adjacent groups, and move individual photos between groups.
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
