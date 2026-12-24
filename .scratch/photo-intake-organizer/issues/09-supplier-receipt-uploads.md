# 09: Supplier Receipt uploads

**What to build:** Add a separate Supplier Receipts page for photos taken when staff unbox goods received at the warehouse. Reuse the finished Customer upload pipeline and views rather than implementing a parallel workflow.

**Blocked by:** Tickets 01–08. Implement last, after the existing Customer and Photo Intake Organizer work is closed.

**Status:** ready-for-agent

- [ ] Enable Supplier uploads through optional Settings. Require a Supplier Folder and a distinct Supplier Proof Forum on the existing Discord server, using the existing bot. Validate folder separation and forum permissions; Customer-only installs need no new setup.
- [x] Scan `<Supplier Folder>/<Supplier name>/<YYYY-MM-DD>/` with the same rules as Customer deliveries. The date is when goods arrived at the warehouse, even if staff unbox them later. Multiple shipments from one Supplier on the same date share one folder.
- [x] Reuse the upload logic: one post per Supplier, titled exactly with its name, with messages labelled by the Indonesian receipt date. Preserve independent upload history even if the name, date, and photo match a Customer upload. Existing Customer uploads must not be repeated or migrated into the Supplier archive.
- [x] On the separate Supplier Receipts page, reuse the table, filters, photo details, upload status, and unplaced-photo reporting. Provide a Supplier-only upload action and result; a Supplier archive failure does not block Customer uploads.
- [x] Leave Photo Intake Organizer Customer-only. Supplier photos must already be organized in the Supplier Folder.

## Comments

- Built ahead of the order this ticket asked for (before 04–07 closed). Settings gain an optional `supplier` block (`SupplierSettings` in `src/settings.rs`); `settings::supplier_upload_engine` returns `Ok(None)` on Customer-only installs. `UploadEngine::new_supplier` reuses the upload pipeline under `UploadNamespace::Supplier`; migration `0006_supplier_receipts.sql` adds the `namespace` column (existing rows stay `customer`) and the `supplier_posts` table. `src/supplier_view.rs` is the Supplier Receipts workspace, reusing `UploadNowView::new_supplier` and `DeliveriesView::new_supplier` with its own engine, so a Supplier failure doesn't block Customer uploads. `src/photo_organizer.rs` has no Supplier path. `upload_ledger::tests::supplier_history_is_independent_from_customer_history` covers the independent history.
- **Left for the Settings box:** setup never calls `check_permissions` on the Supplier Proof Forum; it's a typed id (`supplier_forum_id` in `src/setup.rs`), checked only for being non-empty and different from the Customer forum. Folder separation (`Settings::validate_supplier` and the setup save) only rejects identical paths; a Supplier Folder nested inside the Proof Folder, or the reverse, is accepted.
- **Missing tests:** `tests/upload_engine.rs` has no Supplier pass: scanning `<Supplier Folder>/<Supplier>/<YYYY-MM-DD>/`, one Supplier Post per Supplier in the Supplier forum, and no repeat of a matching Customer upload.
- Once that lands, check the Supplier Receipts workspace in the real window, and on the office Windows PC.
