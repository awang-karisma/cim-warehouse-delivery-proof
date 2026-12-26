# AGENTS.md

## Agent skills

### Issue tracker

Issues live as local markdown files under `.scratch/<feature-slug>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`, plus the local `done`, recorded as a `Status:` line in each issue file. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Project quirks

### Naming

The product is "Bukti Kirim"; the crate, binary, app data and config folders are `warehouse-delivery-proof`; environment variables start with `BUKTI_KIRIM_`.

### Before committing

Run what CI runs: `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`. Edition 2024 clippy wants let-chains (`if a && let Some(x) = b`) where an `if` nests an `if let`.

### Git history

The maintainer squashes and rewrites `dev`, and semantic-release pushes `chore(release)` commits to `dev` and `main`. Start new work from `origin/dev` after a fetch. In ticket comments, point at files and identifiers; branch names and commit hashes go stale.

### Tickets

When a ticket's boxes are all ticked, set `Status: done`. When only a person can tick the rest (a check on the office Windows PC or a staff phone, a run with live credentials), set `ready-for-human` and say under `## Comments` what is left.

### Windows

Nothing compiles for Windows locally: CI is the first Windows build, and Windows behaviour is a manual check for the maintainer. Native dependencies need packaging (libheif ships as vcpkg DLLs, ADR 0003); a pure-Rust or `bundled` crate keeps the package unchanged.

### Discord

All Discord access goes through the Proof Forum port (ADR 0001); the app only uploads and never deletes in Discord (ADR 0002). Wherever the bot token is read, register it with `activity_log::redact` so it never reaches the log.

The live tests (`tests/proof_forum_contract.rs`, `tests/setup_contract.rs`) run when the `BUKTI_KIRIM_TEST_*` variables from `.env` are set (see `.env.example`), and skip otherwise. Each live run leaves `bk-test-…` Customer Posts in the test server's Proof Forum, so run them when a change touches the Discord adapter or setup, and tell the maintainer the forum needs tidying.

### Database

Local state is SQLite with numbered migrations (ADR 0004, README "Database and migrations"). The app only ever migrates forward: it refuses a database it can't trust and leaves the file in place. A schema change is a new `migrations/NNNN_<slug>.sql` file; a migration listed in `migrations/released.txt` is frozen. Resetting a development database is a manual step for the developer (`scripts/reset-dev-database.sh`), never app code.

### UI text

Every new string gets a key in both `locales/id.ftl` and `locales/en.ftl` (README "Translation"). Labels posted to Discord stay Indonesian whatever the UI language. To check the real window, drive it with the `driver` feature (README "Checking the GUI").
