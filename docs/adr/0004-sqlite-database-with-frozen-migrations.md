# SQLite database with migrations frozen at each stable release

The app keeps its local state (today the upload ledger; later Responsible Staff and Courier names and verification results) in one SQLite database, `warehouse-delivery-proof.sqlite3` in the app's data folder, through `rusqlite` with SQLite compiled in (`bundled`), so the Windows package gains no DLL. It replaces the first `upload-ledger.json`, which was read whole at start and rewritten whole after every confirmed message: fine for a test run, but at a warehouse's pace (tens of thousands of photos a year) a file of tens of megabytes rewritten all day, and every later ticket's query hand-written over it. Settings and preferences stay small TOML/JSON files.

The schema changes only through numbered migrations (`migrations/NNNN_<slug>.sql`). Opening the database applies the missing ones in one transaction and records each with its checksum. **The app never deletes or recreates the database.** When an applied migration has changed, or the database is from a newer app, it refuses to open it and says why; losing the ledger would mean re-uploading every photo.

**Development and release differ only in what may change.** On `dev`, a migration not yet released may be edited; the developer then deletes their own database by hand (`scripts/reset-dev-database.sh`). Before `dev` is merged into `main`, `scripts/release-migrations.sh` lists every migration with its checksum in `migrations/released.txt`. From then on a test fails if a released migration changes, and CI refuses a stable release from `main` with an unreleased one. Staff PCs only ever run stable releases, so their databases only move forward through migrations.

## Considered options

- **Keep the JSON file.** Simplest, but full rewrites and in-memory scans grow with every photo, and each new question (counts per Delivery, previous names, verification) needs more hand-written code.
- **Recreate the database on a schema mismatch in development builds.** Rejected: an automatic delete in the app is one wrong condition away from wiping a staff PC's ledger. Deleting stays a deliberate, manual developer step.
