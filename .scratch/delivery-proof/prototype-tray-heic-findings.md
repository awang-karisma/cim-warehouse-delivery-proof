# Prototype findings: tray, window and HEIC (Rust + GPUI Kit)

A throwaway spike (since deleted) answered ADR 0003's open Windows risks: can one Rust binary run a GPUI Kit window, a system tray icon and libheif HEIC→JPEG conversion together, and keep running with no window open? **Yes, on Linux (Hyprland, Wayland) and on the office Windows PC.** This file keeps what the real app needs from it: the versions that worked, the working patterns, the Windows packaging, and every pitfall hit on the way. Decisions live in `docs/adr/0003-rust-gpui-kit-windows-ci.md`.

## Verified

| Behaviour | Linux | Windows |
|---|---|---|
| Tray icon appears; every popup menu item clickable | ✅ | ✅ |
| Tray → open the window | ✅ | ✅ |
| Tray → open again activates the existing window | ✅ | not separately confirmed |
| Close window → app keeps running in the tray; tray reopens it | ✅ | not separately confirmed |
| Start with tray only, no window (start-on-boot) | ✅ | not separately confirmed |
| Tray → Quit exits the process | ✅ | not separately confirmed |
| HEIC → JPEG, 4000×3000, decode on a background thread | ✅ ~240 ms | ✅ ~243 ms (CI smoke test) |
| Real-world HEIC photo from the internet → JPEG | n/a | ✅ |
| OS file picker (`prompt_for_paths`) | ✅ | not separately confirmed |
| Photo straight from a staff Samsung phone, orientation correct | ❓ untested | ❓ untested |

"Not separately confirmed" items worked on Linux with the same code path and are worth a quick manual check when the real app first runs on Windows.

## Versions that worked (pin exactly)

```toml
[dependencies]
gpui-kit = "=1.0.0"            # re-exports GPUI 0.3.0; never list gpui itself
libheif-rs = { version = "=3.0.0", features = ["image"] }   # image-crate decoder hooks
image = { version = "0.25.10", features = ["jpeg", "png"] }
# ksni: D-Bus tray on Linux with its own worker thread, no GTK loop. Ignored on Windows.
tray-icon = { version = "=0.28.0", default-features = false, features = ["ksni"] }
```

GPUI is pre-1.0 and GPUI Kit releases weekly: upgrade deliberately, never by `cargo update` alone.

## Patterns

### App lifetime: the tray owns it

GPUI's default `QuitMode` quits when the last window closes (on Linux and Windows). A tray app must opt out, and quit only from the tray:

```rust
gpui_kit::application()
    .with_assets(gpui_kit::assets::Assets) // without it, components' icons render blank
    .run(move |cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::Explicit); // closing the window no longer quits
        cx.on_window_closed(|cx, _| { /* clear the stored window handle */ }).detach();
        build_tray(cx);
        if !started_hidden { show_window(cx); }
    });
// Quit: cx.quit() from the tray's Quit item.
```

### Tray: create on GPUI's main thread, poll its channels

- **Windows:** `tray-icon` must be created on a thread running a Win32 message loop. GPUI's main thread is one: build the tray inside `run(|cx| …)`, not on a spawned thread. Verified on Windows.
- **Linux:** the default `libappindicator` backend needs a GTK loop on its thread, which GPUI doesn't run; the `ksni` feature avoids GTK entirely.
- GPUI has no event-loop proxy to wake on tray events, so a foreground task polls the channels every 100 ms (latency is unnoticeable). Keep the `TrayIcon` alive (store it in app state), or the icon disappears.

```rust
let menu = Menu::new();
menu.append(&MenuItem::with_id("show", "Show window", true, None))?;
menu.append(&PredefinedMenuItem::separator())?;
menu.append(&MenuItem::with_id("quit", "Quit", true, None))?;
let tray = TrayIconBuilder::new()
    .with_menu(Box::new(menu))
    .with_tooltip(DISPLAY_NAME)
    .with_icon(Icon::from_rgba(rgba, 32, 32)?)
    .build()?; // store it; dropping it removes the icon

cx.spawn(async move |cx| loop {
    cx.background_executor().timer(Duration::from_millis(100)).await;
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        let id = event.id.0.clone();
        cx.update(|cx| match id.as_str() {
            "show" => show_window(cx),
            "quit" => cx.quit(),
            _ => {}
        });
    }
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if let TrayIconEvent::DoubleClick { .. } = event { cx.update(show_window); }
    }
})
.detach();
```

### Window: open once, re-activate after

Open windows with `gpui_kit::open_window` (it wraps the view in GPUI Kit's `Root`); it resolves asynchronously, so store the handle when the task completes. On "show", try activating the stored handle first; it fails once the window was closed, then open a new one.

```rust
if let Some(handle) = stored_window {
    if handle.update(cx, |_, window, _| window.activate_window()).is_ok() { return; }
}
let task = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| MainView));
cx.spawn(async move |cx| {
    if let Ok((handle, _view)) = task.await { cx.update(|cx| store(cx, handle)); }
}).detach();
// A "hide to tray" button is just window.remove_window().
```

### HEIC → JPEG off the UI thread

```rust
libheif_rs::integration::image::register_all_decoding_hooks(); // once; then image::open reads HEIC
let img = image::open(input)?;          // decode ≈ 240 ms for 4000×3000
let rgb = img.to_rgb8();
JpegEncoder::new_with_quality(BufWriter::new(File::create(output)?), 85).encode_image(&rgb)?;
```

Run it with `cx.background_executor().spawn(…)` and report back through `cx.spawn` + `cx.update`; the UI stayed responsive. JPEG encoding dominates a debug build (~2 s); release is fast.

### OS file picker

```rust
let picked = cx.prompt_for_paths(PathPromptOptions {
    files: true, directories: false, multiple: false,
    prompt: Some("Choose a HEIC photo".into()),
});
// picked.await: Ok(Ok(Some(paths))) chosen, Ok(Ok(None)) cancelled, Ok(Err(e)) failed.
```

On Linux it goes through xdg-desktop-portal: the first dialog can take several seconds, and the desktop needs a portal backend with a FileChooser (on Hyprland, `xdg-desktop-portal-gtk`).

## Windows packaging (libheif)

libheif-sys finds libheif through vcpkg-rs. What worked in CI (`windows-latest`, which has vcpkg at `C:\vcpkg` and the Windows SDK for GPUI's shader compiler `fxc.exe`):

```yaml
env:
  VCPKG_ROOT: C:\vcpkg
  VCPKG_TRIPLET: x64-windows-release      # official triplet: DLLs, release only
  VCPKGRS_TRIPLET: x64-windows-release    # tells vcpkg-rs which triplet to link
  VCPKGRS_DYNAMIC: "1"                    # required by vcpkg-rs for a non-static triplet
  VCPKG_PACKAGES: libheif[core,libde265]  # decoder only
  VCPKG_CACHE_NAME: libheif-core-libde265 # cache keys may not contain commas
  VCPKG_BINARY_SOURCES: clear;files,${{ github.workspace }}\.vcpkg-bincache,readwrite
steps:
  - id: vcpkg
    run: |
      mkdir -p "$GITHUB_WORKSPACE/.vcpkg-bincache"
      echo "rev=$(git -C "$VCPKG_ROOT" rev-parse HEAD)" >> "$GITHUB_OUTPUT"
  - uses: actions/cache@v4
    with:
      path: .vcpkg-bincache
      key: vcpkg-${{ env.VCPKG_TRIPLET }}-${{ env.VCPKG_CACHE_NAME }}-${{ steps.vcpkg.outputs.rev }}
      restore-keys: |
        vcpkg-${{ env.VCPKG_TRIPLET }}-${{ env.VCPKG_CACHE_NAME }}-
        vcpkg-${{ env.VCPKG_TRIPLET }}-
  - run: vcpkg install "$VCPKG_PACKAGES" --triplet "$VCPKG_TRIPLET"
```

- **Ship the DLLs next to the exe:** `heif.dll` and `libde265.dll` from `$VCPKG_ROOT/installed/x64-windows-release/bin/`. The planned installer must include them.
- **Build time:** libheif with vcpkg defaults took 12.7 min uncached (default features include `hevc`, the x265 *encoder*, and the default triplet builds debug + release); decoder-only + release-only took 3.9 min, and the binary cache restores it in seconds afterwards. A cold GPUI release build on Windows took ~11.5 min; `Swatinem/rust-cache` covers it. Both caches are saved only when the job succeeds.
- **Smoke test before packaging:** a `--heic-only IN OUT` mode that decodes the bundled sample from the bundle folder proved the DLLs load. Worth keeping as a CI check in the real app.
- **Licences:** libheif and libde265 are LGPL, fine as separately loaded DLLs. The pure-Rust `heic` crate is AGPL-or-commercial: avoid.

## Pitfalls hit

- **Runtime paths:** never use `env!("CARGO_MANIFEST_DIR")` at runtime; it is the build machine's path (`D:\a\…` on CI). Resolve bundled files next to `std::env::current_exe()`.
- **7-Zip from Git Bash:** Git Bash does not convert path arguments containing `*`, so `7z a out.zip "/d/a/_temp/dir/*"` reached 7-Zip as `\d\a\_temp\dir\`, produced an empty 22-byte archive and exited 1. Zip from inside the folder (`cd dir && 7z a "$zip" ./*`) and check the listing for the expected files.
- **`actions/cache` keys:** may not contain commas, so a vcpkg spec like `libheif[core,libde265]` can't go in a key.
- **Stale cargo index:** "failed to select a version for `resvg = ^0.49`" while crates.io had it: `cargo update` refreshed the index.
- **Release labels:** labels on GitHub release assets replace the file names on the release page; release config uses unlabelled `dist/*`.

## Testing the tray on Linux without clicking

The tray (ksni) is a D-Bus StatusNotifierItem, so it can be driven from a script:

```sh
SVC=$(busctl --user list | awk '/StatusNotifierItem-<pid>-/{print $1}')
busctl --user --json=short call $SVC /MenuBar com.canonical.dbusmenu GetLayout iias -- 0 -1 0   # item ids
busctl --user call $SVC /MenuBar com.canonical.dbusmenu Event isvu <id> clicked s "" 0          # click
```

On Hyprland (Lua config), close a window by address with `hyprctl dispatch "hl.dsp.window.close({ window = 'address:0x…' })"`; `hyprctl clients -j` lists windows with their pid.
