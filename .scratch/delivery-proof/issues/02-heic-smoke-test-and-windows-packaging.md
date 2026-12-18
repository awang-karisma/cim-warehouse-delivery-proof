# 02: HEIC smoke test and Windows libheif packaging

**What to build:** `--heic-only IN OUT` converts a HEIC photo to a JPEG and exits, with no window or tray. The Windows release build ships the libheif DLLs next to the exe, and CI proves they load by running this smoke test on the packaged folder before anything is published. Follow the "Windows packaging (libheif)" section of the prototype findings.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] `--heic-only IN OUT` decodes a HEIC photo with libheif and writes a quality-85 JPEG; it exits non-zero with an error on failure
- [x] A small sample HEIC is bundled for the smoke test and found next to the executable
- [x] Windows CI installs `libheif[core,libde265]` with vcpkg on the `x64-windows-release` triplet (decoder only, release only), with vcpkg binary caching
- [x] The Windows release zip contains `heif.dll` and `libde265.dll` next to the exe, and CI checks the archive listing for them
- [x] CI runs the smoke test from the packaged folder on Windows, and from the build on Linux (against system libheif), before publishing
- [x] Linux CI installs the libheif development package
- [x] The README notes that libheif and libde265 are LGPL and shipped as separate DLLs

## Comments

- Landed on `dev` in `5d863ef` and `88721c4`, merged with the HEIC conversion in `178affd`. Conversion lives in `src/heic.rs` (`decode`, `encode_jpeg`, `convert_to_jpeg`) for reuse by ticket 06; the CLI mode is `src/heic_only.rs`.
- **CI pending:** the workflow changes were checked locally only (actionlint 1.7.12, `bash -n` on every `run:` script, and the Linux stage, version, smoke-test and package steps run against a local release build). The Windows vcpkg, DLL copy, 7-Zip listing and smoke-test steps run for the first time when the maintainer pushes. actionlint's only complaint, `concurrency.queue`, predates this ticket.
- **Deviation:** `libheif-rs` is pinned `=3.0.0` as in the findings, but with `default-features = false, features = ["image", "v1_17"]` instead of the default `latest` (libheif ≥ 1.23 API). Ubuntu's `libheif-dev` is older than 1.23 (24.04 ships 1.17.6), so the default would fail the Linux pkg-config probe. Nothing used needs a newer API; raise the feature when the runners' libheif allows.
- **Lookup next to the exe:** a relative `IN` that doesn't exist in the working directory is resolved next to `current_exe()`. CI runs `--heic-only sample.heic smoke.jpg` from a sibling `smoke/` folder, so it proves that lookup as well as DLL loading. `tests/heic_only.rs` covers the same by copying the binary and the sample into a temp folder.
- **Sample:** `assets/sample.heic` (1.2 KB, 320×240, 8-bit 4:2:0) was generated locally with ImageMagick (synthetic gradient and shapes) and `heif-enc` (x265). It contains no third-party content. The Linux tarball also ships it, alongside the binary.
- **Windows `--version` check:** it now runs the packaged exe, because the Windows exe can't start without `heif.dll` and `libde265.dll` beside it (they aren't on the runner's `PATH`).
