# 07: Automatic uploads and status

**What to build:** Staff no longer need to click anything: new Pending Photos are uploaded soon after they appear, once they've finished copying. The window shows upload progress, and the tray tooltip says whether the app is idle, uploading, or has a problem. "Upload now" still forces a pass immediately.

**Blocked by:** 01, 03

**Status:** ready-for-human

- [x] A filesystem watcher on the Proof Folder schedules an upload pass when photos are added or moved, and a periodic rescan does the same as a safety net
- [x] A photo is uploaded only once settled: its size and modification time haven't changed for a short quiet period, so a half-copied file is never uploaded
- [x] Only one upload pass runs at a time; triggers during a pass queue a single follow-up pass
- [x] The window shows progress during a pass (photos done of total, current Customer and Delivery Date)
- [x] The tray tooltip shows idle, uploading or problem, and updates as the state changes
- [x] Engine tests cover settle detection and single-pass behaviour with a controllable clock
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Built. The non-GUI part is `src/auto_upload.rs`: `SettleTracker` (size and modification time unchanged for `QUIET_PERIOD`, 5 s) and `PassScheduler` (first pass at start-up, one pass at a time, requests during a pass coalesce into one follow-up, watcher changes debounced by the quiet period, a rescan every 5 minutes, a retry when a skipped photo should have settled). Both run on the `Stopwatch` trait in `src/clock.rs`; tests use `ManualStopwatch`. `UploadEngine::upload_pass_observed` takes a `PassObserver` that filters unsettled photos and receives `UploadProgress` (done of total, current `DeliveryKey`) as each Delivery starts and ends; `upload_pass` is that with every photo settled. Engine-level tests are in `tests/automatic_uploads.rs`.
- The shell runs one `Uploader` per archive (`src/shell/uploads.rs`, Customer and Supplier), alive without the window, each with its own `notify` watcher, scheduler, settle tracker and problem slot (`Shell::upload_problems`), so a Supplier failure never stops Customer uploads. `UploadNowView` (`src/upload_now_view.rs`) now only asks its `Uploader` for a pass, shows the progress line (`upload-progress`, `supplier-upload-progress`) and re-emits the uploader's `UploadPassFinished`, which automatic passes emit too. The tray tooltip (`tray::status`) shows `tray-tooltip-idle`, `tray-tooltip-uploading` or `tray-tooltip-problem`.
- Left for the maintainer, since no agent drives the real window or tray: on Linux and on the office Windows PC, copy photos into a Delivery Folder with the app in the tray and check they upload a few seconds after the copy ends (a large copy over the network too, so a half-copied file is never uploaded), the progress line in the window during a pass, the tooltip changing between idle, uploading and a problem, and that a broken Supplier setup leaves Customer uploads running. The watcher on Windows (ReadDirectoryChangesW through `notify`) is untested until then; the 5-minute rescan covers it if it misses events.
- Note: a photo copied less than 5 s before "Upload now" is skipped by that pass, which can say "nothing to upload"; the follow-up pass uploads it once it has settled.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - Copying 12 photos (25 MB) into a new Delivery Folder with the app running: the copy ended at 15:59:28, the pass at 15:59:32 skipped the still-settling files, the pass at 15:59:38 uploaded all 12 in three messages. No half-copied file went up.
  - The status bar shows the progress bar and "Mengunggah 4 dari 12 foto: <Customer>, 19 Desember 2026" during a pass, moving on to the next Delivery.
  - The tray tooltip (read over D-Bus) changes between "siaga, menunggu foto baru", "mengunggah foto…" and "… — Unggahan berhenti".
  - A Supplier archive pointed at a forum id that doesn't exist stops only Penerimaan Barang (red segment, banner); the Customer pass in the same run uploaded its 3 photos.
  - Left: the same on the office Windows PC (the `notify` watcher there), and a copy over the network.
