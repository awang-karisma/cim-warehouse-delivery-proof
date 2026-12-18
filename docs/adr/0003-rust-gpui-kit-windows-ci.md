# Rust + GPUI Kit, Windows builds in CI

The desktop app is written in Rust with GPUI and GPUI Kit (longbridge's `gpui-kit`): a native-rendered UI with the rich components this app needs (DataTable, Stepper for the setup wizard, Dialog, cached URL images for the gallery), with Electron ruled out by preference. GPUI is pre-1.0 and GPUI Kit releases weekly, so both are pinned to exact versions and upgraded deliberately; GPUI's Windows release build needs the Windows SDK's shader compiler, so the Windows installer is built on a Windows CI runner rather than cross-compiled from the Linux dev machine.

## Considered Options

- **Go + Fyne**: more mature, built-in tray, pure-Go HEIC and an Indonesian date parser, but a plainer look and more hand-built UI (gallery, caching).
- **Go + Gio**: trivial cross-compiles, but almost no ready-made widgets.

## Consequences

Verified by a throwaway tray + HEIC spike (code not kept; working patterns, pins and pitfalls in `.scratch/delivery-proof/prototype-tray-heic-findings.md`), on Linux (Hyprland) and on the office Windows PC:

- **Tray:** GPUI has none, but `tray-icon` 0.28 works alongside it. On Windows it is created on GPUI's main thread, whose message loop drives it; on Linux the `ksni` D-Bus backend runs its own thread, with no GTK loop. Tray events are polled from a GPUI foreground task every 100 ms, and `QuitMode::Explicit` keeps the app alive with no window open.
- **HEIC:** `libheif-rs` 3.0 against native libheif, shipped as `heif.dll` and `libde265.dll` next to the exe on Windows. CI installs it with vcpkg as `libheif[core,libde265]` on the `x64-windows-release` triplet: decoder only (libheif's default `hevc` feature is the x265 *encoder*) and release only, with vcpkg binary caching. A 4000×3000 sample decodes in about 240 ms, and a real-world HEIC photo converted to JPEG correctly on the office Windows PC. Photos taken directly on staff's Samsung phones are still untested.
- **Dates:** no Rust date parser is confirmed for Indonesian, so expect a small hand-written parser.
