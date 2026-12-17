# Bukti Kirim

`warehouse-delivery-proof`: desktop app that uploads delivery Proof Photos from a local Proof Folder (`<Customer>/<YYYY-MM-DD>/`) to the company's Discord server: one Customer Post per Customer in a single Proof Forum. Domain language lives in [`GLOSSARY.md`](GLOSSARY.md), decisions in [`docs/adr/`](docs/adr/).

The app is not built yet; the root crate is a skeleton that carries the release version and the HEIC smoke test.

```sh
cargo run -- --version   # warehouse-delivery-proof 0.0.0-dev (commit unknown)
cargo run -- --heic-only assets/sample.heic out.jpg   # HEIC → quality-85 JPEG, then exit
```

`--heic-only IN OUT` is the HEIC smoke test: it converts one photo with no window or tray and exits non-zero on failure. A relative `IN` that doesn't exist in the working directory is looked up next to the executable, where release packages ship `sample.heic`; CI runs `--heic-only sample.heic smoke.jpg` from outside the package folder before anything is published.

## HEIC and libheif

HEIC photos are decoded by the native [libheif](https://github.com/strukturag/libheif) library with the [libde265](https://github.com/strukturag/libde265) HEVC decoder, through [`libheif-rs`](https://crates.io/crates/libheif-rs).

- **Linux:** install libheif 1.17 or later with its libde265 plugin to build and run (Debian/Ubuntu: `libheif-dev libheif-plugin-libde265`; Arch: `libheif`).
- **Windows:** CI installs `libheif[core,libde265]` with vcpkg on the `x64-windows-release` triplet (decoder only, release only) and ships `heif.dll` and `libde265.dll` next to the exe. To build locally, do the same and set `VCPKG_ROOT`, `VCPKGRS_TRIPLET=x64-windows-release` and `VCPKGRS_DYNAMIC=1`; the exe only starts with the two DLLs beside it or on `PATH`.

**Licences:** libheif and libde265 are licensed under the LGPL (libheif LGPL-3.0, libde265 LGPL-3.0). They are not compiled into the executable: the Windows build ships them unmodified as the separate DLLs `heif.dll` and `libde265.dll`, which can be replaced with other compatible builds, and the Linux build uses the system's libheif.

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
