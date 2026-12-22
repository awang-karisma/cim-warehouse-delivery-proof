# 09: Supplier Receipt uploads

**What to build:** Add a separate Supplier Receipts page for photos taken when staff unbox goods received at the warehouse. Reuse the finished Customer upload pipeline and views rather than implementing a parallel workflow.

**Blocked by:** Tickets 01–08. Implement last, after the existing Customer and Photo Intake Organizer work is closed.

Status: needs-triage

- [ ] Enable Supplier uploads through optional Settings. Require a Supplier Folder and a distinct Supplier Proof Forum on the existing Discord server, using the existing bot. Validate folder separation and forum permissions; Customer-only installs need no new setup.
- [ ] Scan `<Supplier Folder>/<Supplier name>/<YYYY-MM-DD>/` with the same rules as Customer deliveries. The date is when goods arrived at the warehouse, even if staff unbox them later. Multiple shipments from one Supplier on the same date share one folder.
- [ ] Reuse the upload logic: one post per Supplier, titled exactly with its name, with messages labelled by the Indonesian receipt date. Preserve independent upload history even if the name, date, and photo match a Customer upload. Existing Customer uploads must not be repeated or migrated into the Supplier archive.
- [ ] On the separate Supplier Receipts page, reuse the table, filters, photo details, upload status, and unplaced-photo reporting. Provide a Supplier-only upload action and result; a Supplier archive failure does not block Customer uploads.
- [ ] Leave Photo Intake Organizer Customer-only. Supplier photos must already be organized in the Supplier Folder.
