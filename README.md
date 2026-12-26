# Bukti Kirim

`warehouse-delivery-proof`: desktop app that uploads delivery Proof Photos from a local Proof Folder (`<Customer>/<YYYY-MM-DD>/`) to the company's Discord server: one Customer Post per Customer in a single Proof Forum. Domain language lives in [`GLOSSARY.md`](GLOSSARY.md), decisions in [`docs/adr/`](docs/adr/).

The app lives in the system tray. Closing its window hides it to the tray; "Quit" in the tray menu is the only way to exit.

```sh
cargo run                        # tray icon and main window
cargo run -- --start-hidden      # tray icon only (start-on-boot)
cargo run -- --version           # warehouse-delivery-proof 0.0.0-dev (commit unknown)
cargo run -- --heic-only assets/sample.heic out.jpg   # HEIC → quality-85 JPEG, then exit
```

On Linux the build needs the libxcb and libxkbcommon development packages (see the CI workflow), and the tray needs a desktop with a StatusNotifierItem host.

`--heic-only IN OUT` is the HEIC smoke test: it converts one photo with no window or tray and exits non-zero on failure. A relative `IN` that doesn't exist in the working directory is looked up next to the executable, where release packages ship `sample.heic`; CI runs `--heic-only sample.heic smoke.jpg` from outside the package folder before anything is published.

## HEIC and libheif

HEIC photos are decoded by the native [libheif](https://github.com/strukturag/libheif) library with the [libde265](https://github.com/strukturag/libde265) HEVC decoder, through [`libheif-rs`](https://crates.io/crates/libheif-rs).

Before upload, a HEIC/HEIF Pending Photo is converted the right way up to a quality-85 JPEG in the OS temp folder and sent in its place as `<name>.jpg`; the original is never changed, and the upload ledger keeps the original's content hash. Orientation comes from the HEIF rotation and mirror properties, which libheif applies; the EXIF Orientation tag is used only when a file has neither, since iPhones leave it set and applying both would rotate twice. A HEIC that fails to decode is reported for that photo and stays Pending, and the rest of the pass goes on. The engine-test fixtures come from [`tests/fixtures/make-heic-fixtures.sh`](tests/fixtures/make-heic-fixtures.sh).

- **Linux:** install libheif 1.17 or later with its libde265 plugin to build and run (Debian/Ubuntu: `libheif-dev libheif-plugin-libde265`; Arch: `libheif`).
- **Windows:** CI installs `libheif[core,libde265]` with vcpkg on the `x64-windows-release` triplet (decoder only, release only) and ships `heif.dll` and `libde265.dll` next to the exe. To build locally, do the same and set `VCPKG_ROOT`, `VCPKGRS_TRIPLET=x64-windows-release` and `VCPKGRS_DYNAMIC=1`; the exe only starts with the two DLLs beside it or on `PATH`.

**Licences:** libheif and libde265 are licensed under the LGPL (libheif LGPL-3.0, libde265 LGPL-3.0). They are not compiled into the executable: the Windows build ships them unmodified as the separate DLLs `heif.dll` and `libde265.dll`, which can be replaced with other compatible builds, and the Linux build uses the system's libheif.

## Translation

All UI text comes from the Project Fluent catalogs [`locales/id.ftl`](locales/id.ftl) and [`locales/en.ftl`](locales/en.ftl), embedded in the binary. Add every new key to both files; `cargo test` fails if their keys differ, if either fails to parse, or if the code uses a key they lack. In code, use `cx.t("key")` in the shell, or return `Message::new("key").arg("name", value)` ([`src/i18n`](src/i18n/mod.rs)) from code that must not format text itself. The first language follows the computer (English for `en*`, Indonesian otherwise); staff's choice is kept in `preferences.toml` in the app's config folder. Indonesian is the fallback for a missing message. `--version`, logs and the labels posted to Discord are not translated.

## Checking the GUI

Build with `--features driver` and set `GPUI_KIT_DRIVER=socket:/tmp/bk/s` to drive the real window from a script (debug builds only; see `gpui_kit::driver`), e.g. `echo 'click label:English' | socat - UNIX-CONNECT:/tmp/bk/s`. On Linux the tray is a D-Bus StatusNotifierItem and can be driven with `busctl` (see `.scratch/delivery-proof/prototype-tray-heic-findings.md`).

## Releases

Versions follow [Semantic Versioning](https://semver.org/) and are computed from [Conventional Commits](https://www.conventionalcommits.org/) by [semantic-release](https://semantic-release.gitbook.io/) ([`release.config.mjs`](release.config.mjs)). The release tooling has its own root `package.json`; the application is the Rust crate.

### Publish a release

Push to `dev`. The [workflow](.github/workflows/release.yml) runs `cargo fmt`, `clippy` and tests, plans a prerelease (`X.Y.Z-dev.N`), builds the Windows and Linux binaries with that version embedded, and only then commits `CHANGELOG.md`, tags `vX.Y.Z-dev.N` and publishes a GitHub prerelease with both binaries attached. It keeps one open `dev` → `main` pull request listing pending commits. Merge it with **Create a merge commit** (not squash or rebase) to publish the stable release, which also fast-forwards the stable tag back into `dev`. Run `git pull --ff-only` on `dev` before starting more work.

Release rules: `!` or `BREAKING CHANGE:` → major; `feat` → minor; `fix`, `perf`, `revert` and `chore(deps)` → patch. Other commits (`docs`, `ci`, `refactor`, `test`, `chore`) do not release on their own. A manual **Run workflow** with no releasable commits builds binaries versioned `0.0.0-build.g<sha>` as workflow artifacts only, without a tag or GitHub release. Pull request runs only verify.

### Embedded version

[`build.rs`](build.rs) reads `APP_VERSION`, `APP_COMMIT` and `APP_BUILD_DATE` (set by CI from the release plan) into [`src/build_info.rs`](src/build_info.rs); local builds report `0.0.0-dev`. A non-semver `APP_VERSION` fails the build. On Windows the same version is written into the `.exe` file properties (**Properties → Details**: Product version, File version) through [`winresource`](https://crates.io/crates/winresource). CI checks both `--version` and the Windows Product version against the planned version before anything is tagged, and the release config refuses to publish a version other than the one built.

Release assets are named `warehouse-delivery-proof-<os>-<arch>-<version>`: `warehouse-delivery-proof-windows-x86_64-<version>.zip` (the exe, `heif.dll`, `libde265.dll` and `sample.heic`) and `warehouse-delivery-proof-linux-x86_64-<version>.tar.gz` (the binary and `sample.heic`). CI checks each archive's listing for those files. The planned Windows installer and Linux AppImage replace these once the app exists.

### One-time repository setup

1. Push to GitHub with both `dev` and `main`. Enable **Allow merge commits** and disable **Automatically delete head branches**.
2. Tag the root commit as the release baseline and push it; without it the first release would start at 1.0.0:

   ```sh
   git tag -a v0.0.0 "$(git rev-list --max-parents=0 HEAD)" -m 'Release baseline'
   git push origin refs/tags/v0.0.0
   ```

3. For protected branches or required checks, add the Actions secret `REPOSITORY_PUSH_ACCESS`: a fine-grained token limited to this repository with **Contents** and **Pull requests** read/write (plus **Workflows** write if a backmerge carries workflow changes), allowed to push release commits to both branches and create `v*` tags. Without it the built-in `GITHUB_TOKEN` works on unprotected branches once **Settings → Actions → General → Allow GitHub Actions to create and approve pull requests** is enabled; its pushes do not start new workflow runs.

## Uploading

On first launch, the setup wizard chooses the language and Proof Folder,
checks the Discord bot token, invites the bot, selects the server/category/
Proof Forum, and configures start-on-boot. It reopens whenever settings are
incomplete. The token is stored in the operating system credential store and
is never written to `settings.json`, the Proof Folder, or the log. The JSON
settings file contains only the selected destinations and non-secret options.

"Upload now" uploads the JPEG, PNG and HEIC/HEIF Proof Photos of every
`<Customer>/<YYYY-MM-DD>/` Delivery Folder into the Customer Post titled with
the Customer's name, labelled with the Indonesian Delivery Date. What was
uploaded is recorded in the app's SQLite database,
`warehouse-delivery-proof.sqlite3` in the app's data folder, so nothing goes
up twice.

Uploads also run on their own: the app watches the Proof Folder (and the
Supplier Folder, separately) and starts a pass a few seconds after photos are
added or moved, rescans every five minutes in case the watcher missed
something, and uploads a photo only once its size and modification time have
stayed the same for five seconds, so a half-copied file never goes up. One pass
runs at a time per archive; changes and "Upload now" clicks during a pass add a
single follow-up pass. The window shows the pass's progress and the tray
tooltip says whether the app is idle, uploading, or stopped by a problem.

A photo counts as uploaded only once Discord has confirmed its message; when a
pass fails partway, every photo not yet confirmed stays Pending and the next
pass picks it up. The Discord adapter waits out rate limits and retries network
errors and 5xx answers before giving up for that pass. A rejected token, a
missing permission and a missing Proof Forum stop the pass and stay at the top
of the window and in the tray tooltip, in the active language, until a pass
succeeds.

## Database and migrations

The app's local state lives in one SQLite database,
`warehouse-delivery-proof.sqlite3` in the app's data folder (`~/.local/share/warehouse-delivery-proof/`
on Linux, `%APPDATA%\warehouse-delivery-proof\` on Windows). See ADR 0004.

- **Change the schema only with a migration:** add `migrations/NNNN_<slug>.sql`
  (next number) and list it in `MIGRATIONS` in `src/database.rs`. Opening the
  database applies the missing migrations in one transaction.
- **The app never deletes the database.** It refuses to open one whose applied
  migration has changed, or one from a newer app, and reports it as an upload
  record error.
- **During development** an unreleased migration may be edited. Afterwards,
  delete your own database by hand with `scripts/reset-dev-database.sh`
  (this loses your local ledger: already-uploaded photos go up again).
- **Before merging `dev` into `main`,** run `scripts/release-migrations.sh` on
  `dev` and commit `migrations/released.txt`. Released migrations are frozen:
  a test fails if one changes, and CI refuses a PR or push to `main` while a
  migration is unreleased. A later schema change on `dev` needs a new migration,
  which the next stable release applies to staff databases.

## Log file

`warehouse-delivery-proof.log` in the app's data folder (`~/.local/share/warehouse-delivery-proof/` on Linux, `%APPDATA%\warehouse-delivery-proof\` on Windows) records, in English, each upload pass, each uploaded message, rate-limit waits, retries and errors, plus warnings from GPUI and other libraries. When it would pass 1 MiB it is renamed to `warehouse-delivery-proof.log.old` (replacing the previous one), so the two never exceed 2 MiB together. The bot token is replaced with `[redacted]` in every line.

## Live Discord tests

`tests/proof_forum_contract.rs` runs the Proof Forum port contract against the in-memory fake every time, and against the real Discord adapter when these are set (otherwise those tests skip and say so). `tests/setup_contract.rs` checks first-run setup against the same server. Put them in the git-ignored `.env` (see `.env.example`) and load it with `set -a; source .env; set +a`:

| Variable | Value |
|---|---|
| `BUKTI_KIRIM_TEST_DISCORD_TOKEN` | token of the test-only bot |
| `BUKTI_KIRIM_TEST_SERVER_ID` | id of the test Discord server |
| `BUKTI_KIRIM_TEST_PROOF_FORUM_ID` | id of the forum channel used as the Proof Forum on it |

Rate limits, retries and the 401/403/404 mapping can't be provoked reliably on the live server, so `tests/discord_adapter.rs` replays recorded Discord responses from `tests/fixtures/discord/` through an injected transport, with no network and no real waiting. The 401, 403 and 404 responses were recorded from discord.com; the 429 and 5xx ones follow Discord's documented shapes.

The live tests run only locally: CI has no Discord secrets, so there they always skip. Run them when a change touches the Discord adapter or setup. They title their Customer Posts `bk-test-<time>-<pid> <Customer>` and run one at a time; nothing deletes those posts, so tidy the test server's Proof Forum by hand afterwards. Never commit or log the token.
