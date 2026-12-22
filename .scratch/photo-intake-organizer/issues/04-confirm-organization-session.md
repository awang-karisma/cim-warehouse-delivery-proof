# 04: Review and confirm an Organization Session

**What to build:** Staff can review suggested Photo Review Groups, assign Customers and one Responsible Staff member, split/merge/reassign groups, resolve warnings, and confirm photos into the existing `<Customer>/<YYYY-MM-DD>/` Delivery Folder layout. Unconfirmed photos remain in intake.

**Blocked by:** 01: Stable Customer identity and marker migration; 03: Timestamp-based Photo Review Groups.

**Status:** ready-for-agent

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

- The service implementation is merged into dev; worker CI passed, including the organizer tests.
- Remaining implementation: check similar names against Discord Customer Post titles before confirmation, require explicit resolution of warnings, and show a final-review summary. UI redesign and UI tests are deferred by the user.
- After the UI redesign, verify `PhotoOrganizerView` end-to-end on the desktop: scan and edit groups, choose or create Customers including similar-name choices, assign session staff and overrides, review and confirm, and retry failed moves. Check cancellation leaves unconfirmed photos untouched.
- On Windows, verify case-colliding filenames cannot overwrite an existing photo and that the failed move remains visible and retryable.
