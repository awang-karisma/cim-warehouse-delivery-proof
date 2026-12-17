# 02: HEIC smoke test and Windows libheif packaging

**What to build:** `--heic-only IN OUT` converts a HEIC photo to a JPEG and exits, with no window or tray. The Windows release build ships the libheif DLLs next to the exe, and CI proves they load by running this smoke test on the packaged folder before anything is published. Follow the "Windows packaging (libheif)" section of the prototype findings.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] `--heic-only IN OUT` decodes a HEIC photo with libheif and writes a quality-85 JPEG; it exits non-zero with an error on failure
- [ ] A small sample HEIC is bundled for the smoke test and found next to the executable
- [ ] Windows CI installs `libheif[core,libde265]` with vcpkg on the `x64-windows-release` triplet (decoder only, release only), with vcpkg binary caching
- [ ] The Windows release zip contains `heif.dll` and `libde265.dll` next to the exe, and CI checks the archive listing for them
- [ ] CI runs the smoke test from the packaged folder on Windows, and from the build on Linux (against system libheif), before publishing
- [ ] Linux CI installs the libheif development package
- [ ] The README notes that libheif and libde265 are LGPL and shipped as separate DLLs
