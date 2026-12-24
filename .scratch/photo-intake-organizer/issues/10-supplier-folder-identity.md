# 10: Stable Supplier folder identity

**What to build:** Supplier folders follow the same identity rules as Customer folders. A Supplier folder linked to its Discord Supplier Post carries the app-owned `.metadata` marker, so a renamed, copied or accidentally edited Supplier folder is noticed instead of creating a second Supplier Post or uploading into the wrong one. Staff resolve Supplier identity notices with the same choices they have for Customers. Existing Supplier uploads become linked without re-uploading anything.

**Blocked by:** 09: Supplier Receipt uploads (done in code); 01 and 07 for the Customer identity this mirrors.

**Status:** ready-for-agent

- [ ] A Supplier folder linked to an uploaded Supplier Post gets a `.metadata` marker in the same format as a Customer marker (version, Discord Post ID, last known folder name, integrity value), written by the Supplier engine when it creates or first uses the Supplier Post.
- [ ] Supplier identity is stored apart from Customer identity, so a Supplier and a Customer with the same folder name or Post never share a link, a rename decision or a dismissed history. The schema change is a new migration, `migrations/0008_supplier_identity.sql`; migrations in `migrations/released.txt` stay frozen.
- [ ] Existing Supplier uploads (from `supplier_posts` and Supplier rows in `uploaded_photos`) are linked to their Supplier Post without re-uploading; ambiguous history needs a staff decision, as for Customers.
- [ ] A missing or altered Supplier marker produces a persistent notice and offers restoration from the stored identity; the Supplier's uploads stay blocked until it is resolved.
- [ ] A rename of a linked Supplier folder is detected and offers Update Discord Supplier Post or Keep Discord Name; new or never-uploaded Supplier folders produce no rename notice.
- [ ] Two Supplier folders with the same Supplier Post ID (a copied marker) produce an identity conflict and don't upload.
- [ ] A missing linked Supplier folder produces the same "missing folder" notice as a Customer's, which staff can acknowledge while keeping its upload history.
- [ ] Supplier identity notices show in the Supplier Receipts workspace and in tray attention, with the Supplier wording; a Supplier identity problem never blocks Customer uploads, and the reverse.
- [ ] Verify and Free space refuse on a Supplier with an identity notice, as they do for Customers, and never remove a Customer or Supplier folder.
- [ ] The Photo Intake Organizer stays Customer-only.
- [ ] Engine tests against the fake cover the marker being written, a rename, a missing and an altered marker, a copied marker, migration of existing Supplier history, and Customer and Supplier identities staying apart.
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs.

## Comments

- Maintainer decision: Supplier folders follow the Customer folder rule, `.metadata` marker included, and Free space never removes a Customer or Supplier folder (already done in `src/upload_engine/free_space.rs`).
- Today `src/customer_identity.rs` reads and writes only the Customer tables (`customer_links`, `dismissed_customer_history`, `approved_new_customers`, `customer_posts`), and `UploadEngine` runs `reconcile_customers` and `remember_link` only when `namespace == UploadNamespace::Customer` (`src/upload_engine.rs`).
