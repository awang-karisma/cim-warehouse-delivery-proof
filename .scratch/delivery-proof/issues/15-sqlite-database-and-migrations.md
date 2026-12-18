# 15: SQLite database and migrations

**What to build:** Move the upload ledger from `upload-ledger.json` to an SQLite database in the app's data folder, with schema migrations (ADR 0004). During development an unreleased migration may change and the developer deletes their database by hand; the app itself never deletes or recreates it. Once a migration ships to `main` it is frozen, and later schema changes need a new migration that upgrades staff databases.

**Blocked by:** 03

**Status:** done

- [x] The upload ledger lives in `warehouse-delivery-proof.sqlite3` in the app's data folder, through `rusqlite` with bundled SQLite (no new DLL)
- [x] Migrations are numbered files in `migrations/`, applied in one transaction on open and recorded with their checksums
- [x] The app refuses, and keeps, a database whose applied migration changed or that comes from a newer app; a file that isn't a database is an error and left alone
- [x] A failing migration applies nothing
- [x] `scripts/reset-dev-database.sh` deletes the development database after typed confirmation; nothing in the app deletes it
- [x] `scripts/release-migrations.sh` freezes the unreleased migrations into `migrations/released.txt`; a test fails if a released migration changes
- [x] CI fails a PR or push to `main` while a migration is unreleased
- [x] The engine tests pass unchanged against the SQLite ledger

## Comments

- Not imported: the old `upload-ledger.json` is ignored. Only development data existed; delete the file from the data folder.
- `UploadLedger::customer_post` and `is_uploaded` now return `io::Result`, since a query can fail; the engine maps that to `upload-error-ledger` like any other ledger failure.
- WAL journal mode: the database has `-wal` and `-shm` files beside it while open.
- Before the first merge into `main` with this change, run `scripts/release-migrations.sh` on `dev`, or the `main` CI gate fails.
