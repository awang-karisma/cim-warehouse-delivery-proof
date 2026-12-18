# Spec: Bukti Kirim, the delivery Proof Photo uploader

Status: ready-for-agent

## Problem Statement

Delivery Staff take Proof Photos on their phones to show that a delivery to a Customer happened. To free up phone space, they already copy those photos to the office PC. Nothing gets them off that PC and into a durable, shared archive organized by Customer and Delivery Date. Photos sit in ad-hoc folders and can be lost with the PC. Finding the proof for "Puskesmas Ubung on 17 Desember 2026" means digging through someone's computer. Samsung phones save HEIC photos, which Discord doesn't preview. Staff can't easily tell which photos are safely backed up, so they don't know which local copies they can delete.

## Solution

Bukti Kirim is a desktop app that runs in the system tray of the office computer. Staff put Proof Photos in the Proof Folder, laid out as `<Customer name>/<YYYY-MM-DD>/`, the workflow they already have. The app notices Pending Photos and converts HEIC to JPEG. It uploads them to the company Discord server, into a single Proof Forum with one Customer Post per Customer. Each Customer Post is titled exactly with the Customer's name. Within it, each message carries a Delivery's photos and is labelled with the Delivery Date in Indonesian ("17 Desember 2026"), plus the Responsible Staff and Courier when known.

Discord is the archive (ADR 0002). The app only uploads. It never pulls photos down into the Proof Folder, and never deletes anything in Discord. Once the app has checked that the Discord copy still exists, staff can free local space. The app also shows photos that sit outside a valid Delivery Folder (Unplaced Photos) so staff can move them where they belong.

## User Stories

### First setup

1. As Delivery Staff setting up the office PC, I want a step-by-step setup wizard on first launch, so that I can configure the app without editing files.
2. As Delivery Staff, I want to choose the Proof Folder with the OS folder picker, so that I can point the app at the folder I already copy photos into.
3. As Delivery Staff, I want to paste the Discord bot token into the wizard, so that the app can post to the company server.
4. As Delivery Staff, I want the wizard to check the bot token right away and say clearly if it is wrong, so that I don't finish setup with a broken connection.
5. As Delivery Staff, I want the wizard to open Discord's invite page for the bot with exactly the permissions it needs, and to carry on once the bot has joined, so that I don't have to build invite links or look up permission numbers.
6. As Delivery Staff, I want to pick the Discord server, the category and the Proof Forum from lists the app fetches, so that I don't have to copy IDs by hand.
7. As Delivery Staff, I want the wizard to warn me if the bot lacks permission to create posts or attach files in the chosen Proof Forum, so that uploads don't fail later.
8. As Delivery Staff, I want to say whether the app starts when the computer starts, so that uploads keep happening without anyone remembering to open it.
9. As Delivery Staff, I want to reopen and change any setup choice later from a settings screen, so that a new token or a moved forum doesn't mean reinstalling.
10. As Delivery Staff, I want the bot token stored outside the Proof Folder, so that copying or sharing photos never leaks it.

### Running in the background

11. As Delivery Staff, I want the app to live in the system tray, so that it keeps working when its window is closed.
12. As Delivery Staff, I want closing the window to hide it to the tray rather than quit, so that I don't stop uploads by accident.
13. As Delivery Staff, I want "Show window" in the tray menu (and a double-click on the tray icon) to open the window, or bring the open one to the front, so that I never end up with two windows.
14. As Delivery Staff, I want "Quit" in the tray menu to be the only way to stop the app, so that quitting is always deliberate.
15. As Delivery Staff, I want the tray tooltip to show whether the app is idle, uploading, or has a problem, so that I can tell its state at a glance.
16. As Delivery Staff, I want the app to start hidden in the tray when it starts with the computer, so that no window pops up at boot.

### Organizing photos

17. As Delivery Staff, I want to drop photos into `<Proof Folder>/<Customer name>/<YYYY-MM-DD>/`, so that each photo is attributed to the right Customer and Delivery Date with no extra typing.
18. As Delivery Staff, I want a second visit to the same Customer on the same day to go in the same Delivery Folder, so that one Delivery holds all that day's photos.
19. As Delivery Staff, I want the app to list Unplaced Photos (photos at the root, directly in a Customer folder, or in a wrongly named or impossible date folder), with the reason for each, so that I can move them into a valid Delivery Folder.
20. As Delivery Staff, I want Unplaced Photos never to be uploaded, so that no photo gets attached to a guessed Customer or Delivery Date.
21. As Delivery Staff, I want a Delivery Folder dated in the future to count as Unplaced, so that a typo in the year doesn't file proof under the wrong date.
22. As Delivery Staff, I want a list of known Customer names, so that I spell a new Customer folder the same way as its existing Customer Post.
23. As Delivery Staff, I want a warning when a Customer folder name differs from an existing Customer Post only by case or spacing, so that I don't create a duplicate Customer Post by accident.
24. As Delivery Staff, I want files that aren't photos (videos, documents, OS thumbnails such as `Thumbs.db` or `.DS_Store`) ignored, so that only Proof Photos are uploaded.

### Uploading

25. As Delivery Staff, I want new Pending Photos uploaded automatically soon after they appear, so that I don't have to press anything.
26. As Delivery Staff, I want the app to wait until a photo has finished copying before uploading it, so that half-copied files are never uploaded.
27. As Delivery Staff, I want an "Upload now" action, so that I can force an upload pass right away.
28. As Delivery Staff, I want the app to find a Customer's existing Customer Post (including archived ones) by its exact name, so that each Customer keeps one Customer Post.
29. As Delivery Staff, I want the app to create the Customer Post if none exists yet, so that a new Customer needs no manual Discord work.
30. As Delivery Staff, I want each upload message labelled with the Delivery Date in Indonesian (e.g. "17 Desember 2026"), so that anyone scrolling the Customer Post can read the date.
31. As Delivery Staff, I want a Delivery with more photos than one Discord message can hold split across several messages with the same label, so that large Deliveries upload completely.
32. As Delivery Staff, I want HEIC photos converted to JPEG before upload, so that they preview inline in Discord.
33. As Delivery Staff, I want converted photos to keep the orientation they had on the phone, so that proof isn't sideways.
34. As Delivery Staff, I want photos too large for Discord's upload limit shrunk until they fit, so that no photo is stuck forever.
35. As Delivery Staff, I want my original local files left unchanged by conversion, so that the app never damages the only copy before it's backed up.
36. As Delivery Staff, I want a photo uploaded once only, even if the app restarts or the same photo is copied in twice, so that Customer Posts don't fill with duplicates.
37. As Delivery Staff, I want photos added to a Delivery Folder after an earlier upload to go up as a new message with the same Delivery Date label, so that late photos still reach the right place.
38. As Delivery Staff, I want uploads to survive no internet, Discord outages and rate limits by retrying later, so that nothing is lost when the connection drops.
39. As Delivery Staff, I want a clear message when uploading stops for a reason I must fix (invalid token, missing permission, deleted Proof Forum), so that I know who to call.
40. As Delivery Staff, I want the window to show upload progress (photos done of total, current Delivery), so that I know when it's safe to shut the PC down.

### Responsible Staff and Courier

41. As Delivery Staff, I want to set the Responsible Staff for a Delivery, so that the archive shows who was responsible for it.
42. As Delivery Staff, I want to leave Responsible Staff unassigned at upload time, so that a missing name never blocks the backup.
43. As Delivery Staff, I want to fill in or change the Responsible Staff after upload, so that the Delivery's Discord messages get updated in place.
44. As Delivery Staff, I want to optionally record the Courier (e.g. "BSA") for a Delivery, alongside the Responsible Staff, so that the archive shows deliveries carried by an external company.
45. As Delivery Staff, I want to pick Responsible Staff and Courier from names used before, so that spellings stay consistent.

### Overview and verification

46. As Delivery Staff, I want a table of Deliveries (Customer, Delivery Date, photo count, Pending count, Responsible Staff, Courier, status), so that I can see what's done and what's waiting.
47. As Delivery Staff, I want to sort and filter that table by Customer and Delivery Date, so that I find a Delivery quickly.
48. As Delivery Staff, I want to open a Delivery and see its uploaded Proof Photos in a gallery served from Discord, so that I can check what the archive holds without leaving the app.
49. As Delivery Staff, I want a link from a Delivery to its Customer Post in Discord, so that I can share it with whoever asks for proof.
50. As Delivery Staff, I want to mark a Delivery's local photos for freeing space, so that disk space is reclaimed once they're safe.
51. As Delivery Staff, I want the app to check that every photo's Discord copy still exists right before deleting the local file, so that I never delete the last copy.
52. As Delivery Staff, I want photos whose Discord copy is missing turned back into Pending Photos and uploaded again, so that something deleted in Discord is re-archived from the local copy.
53. As Delivery Staff, I want removing a local file or Delivery Folder to never delete anything in Discord, so that Discord stays the archive.
54. As Delivery Staff, I want Customer Posts that exist only in Discord to never create local folders, so that the Proof Folder holds only staging work.

### Release and support

55. As the maintainer, I want the window's About section and `--version` to show the embedded version and commit, so that I know which build the office PC runs.
56. As the maintainer, I want a headless HEIC smoke-test mode, so that CI proves the bundled libheif DLLs load before a release is packaged.
57. As the maintainer, I want the Windows build to ship `heif.dll` and `libde265.dll` next to the exe, so that HEIC conversion works on a clean Windows PC.
58. As the maintainer, I want a log file in the app's data folder, so that I can diagnose failed uploads after the fact.
59. As Delivery Staff, I want the app in Indonesian or English, so that I can use it in the language I read best.
60. As Delivery Staff, I want the app to start in my computer's language (English for an English system, Indonesian otherwise), so that it's right without configuration.
61. As Delivery Staff, I want to switch the language in setup and in settings, with the window updating right away, so that I can change it without restarting.
62. As Delivery Staff, I want Customer Post message labels to stay in Indonesian whatever language the app shows, so that the archive reads consistently for everyone.
63. As the maintainer, I want a missing or extra translation key to fail the tests, so that no screen ships half-translated.
64. As the maintainer, I want the automated tests to run against a real test-only bot on its own Discord test server, prepared the way staff set up the real one, so that the Discord integration is proven against Discord itself and not only against a fake.
65. As the maintainer, I want the live Discord tests to skip cleanly when the test credentials aren't present, so that anyone can run the test suite without access to the test server.

## Implementation Decisions

- **One crate, layered modules.** The existing `warehouse-delivery-proof` crate becomes the app. A UI-free core does all domain work; the GPUI Kit shell (window, tray, wizard, tables, gallery) only drives it and renders its state.
- **The upload engine is the core's single public entry point.** It is built from a settings value, a Proof Forum port, an upload ledger location and a clock. It exposes:
  - **scan**: the current picture of the Proof Folder (Deliveries with Pending and uploaded photos, plus Unplaced Photos with a reason each).
  - **upload pass**: uploads every settled Pending Photo and reports progress events.
  - **set delivery details**: Responsible Staff and Courier for a Delivery, editing the already-uploaded messages.
  - **free space**: verify, then delete local files for a Delivery.
  - **verify**: re-check that the Discord copies exist and demote missing ones to Pending.

  The shell calls only these.
- **Proof Forum port (the Discord seam from ADR 0001).** One trait covers every Discord operation the app needs:
  - list the Customer Posts in the Proof Forum, active and archived;
  - create a Customer Post with a title and a first message;
  - post a message with a label and attachments, returning the message and attachment ids;
  - edit a message's label;
  - fetch a message to confirm it and its attachments still exist;
  - identify the bot (its application id, and whether it is public) for the invite link, then list servers, categories and forums and check permissions, for setup.

  The production adapter talks to Discord's REST API with the bot token; no gateway connection is needed. It honours Discord's rate-limit headers, retries transient failures with backoff, and maps auth and permission failures to distinct errors that stop the pass. A later central server (ADR 0001) is a second adapter behind the same trait.
- **Proof Folder scanner.** A pure function from a directory tree to Deliveries and Unplaced Photos.
  - Valid Delivery Folders are exactly two levels deep.
  - The date segment must be a real `YYYY-MM-DD` calendar date, not after today in the company's local timezone.
  - Photos are recognised by extension (JPEG, PNG, HEIC/HEIF, case-insensitive).
  - Hidden files and OS thumbnail files are ignored.
  - A file is "settled" once its size and modification time haven't changed for a short quiet period.
- **Customer identity is the folder name, matched exactly** against Customer Post titles, as the glossary says. Near matches (case or whitespace) are flagged to staff but never merged automatically. Names longer than Discord's post-title limit are reported as Unplaced.
- **Indonesian date module.** Hand-written formatter and parser for "17 Desember 2026" (month names Januari–Desember, no leading zero on the day), as ADR 0003 anticipates. The formatter makes message labels. The parser reads labels back when the ledger is rebuilt from a Customer Post.
- **Message label format.** First line: the Indonesian Delivery Date. Following lines, only when set: Responsible Staff and Courier. Editing details rewrites the labels of all of that Delivery's messages.
- **Photo preparation.** Runs on GPUI's background executor in the shell and on plain threads in tests.
  - HEIC/HEIF is decoded with `libheif-rs` and written as a JPEG at quality 85 to a temp/cache location, never over the original.
  - EXIF orientation is applied before encoding.
  - Any photo over Discord's per-file limit is downscaled and re-encoded until it fits.
  - Crate versions are pinned exactly as in the spike findings (GPUI Kit 1.0.0, `libheif-rs` 3.0.0, `tray-icon` 0.28.0 with `ksni`, `image` 0.25).
- **Upload ledger.** Tables in the app's SQLite database in the app's data folder, not in the Proof Folder. The schema changes only through migrations, frozen at each stable release (ADR 0004).
  - Per Customer it records the Customer Post id. Per uploaded photo it records the Customer, the Delivery Date, the content hash of the original file, the message id, the attachment id and the local path.
  - A photo is Pending when its (Customer, Delivery Date, content hash) has no entry, which handles restarts, renames and duplicate copies.
  - Ledger writes happen only after Discord confirms the message, so a crash can at worst re-upload, never lose.
- **Batching.** Pending Photos of one Delivery are grouped into messages that respect Discord's attachments-per-message and total-size limits. Each message carries the Delivery's label.
- **Triggering.** A filesystem watcher on the Proof Folder, plus a periodic rescan as a safety net, schedules upload passes. "Upload now" runs one immediately. Only one pass runs at a time.
- **Free space.** Verify every photo of the Delivery through the port first. Delete local originals only for verified photos. Remove the Delivery Folder only when it is empty. Never touch Discord.
- **Settings.** Proof Folder path, server, category and Proof Forum ids, start-on-boot, and the company timezone. The default timezone is the PC's local zone; the office runs on WITA. Kept in the app's config folder. The bot token goes in the OS credential store.
- **App shell.** Patterns from the spike findings:
  - `QuitMode::Explicit`, with Quit only from the tray.
  - The tray is built on GPUI's main thread and polled every 100 ms.
  - Showing the window activates the stored window handle, or opens a new window.
  - Assets are registered with `with_assets`.
  - Bundled files are resolved next to `current_exe()`, never via `CARGO_MANIFEST_DIR`.
  - Views: the setup wizard (Stepper), the Deliveries table (DataTable), Unplaced Photos, a Delivery detail with a gallery from Discord attachment URLs (cached URL images, display only: nothing is saved into the Proof Folder), settings and About.
- **Translation system.** All user-facing text goes through one translation layer. This covers the window, tray menu and tooltip, wizard, settings, status and error messages.
  - Catalogs use Project Fluent, one per language (Indonesian and English), embedded in the binary. Fluent handles English plurals and variables, which Indonesian doesn't need.
  - No UI string is hard-coded outside the catalogs. Core errors carry a message key plus arguments, and only the shell turns them into text.
  - The active language is a setting. Its default comes from the OS locale: English for `en*`, Indonesian for everything else. Indonesian is also the fallback for a missing message.
  - Changing the language re-renders open views immediately.
  - Not translated: message labels posted to Discord (always Indonesian, from the Indonesian date module), log files (English, for the maintainer) and `--version` output.
- **Command-line modes.** `--version` stays. `--start-hidden` is used for start-on-boot. `--heic-only IN OUT` is kept as the CI smoke test.
- **Packaging.** The Windows CI build installs `libheif[core,libde265]` via vcpkg on `x64-windows-release` (per the findings) and puts the two DLLs next to the exe in the release zip. Linux builds link against system libheif.

## Testing Decisions

- **What a good test is:** it drives the upload engine's public interface and asserts what a staff member or the Discord archive would observe: which messages exist in which Customer Post with which labels and attachments, what scan reports as Pending or Unplaced and why, which local files remain. Tests don't assert on internal module calls, ledger layout or batching internals.
- **Single seam: the upload engine with a fake Proof Forum.** Tests build a Proof Folder in a temp directory, an in-memory Proof Forum fake that implements the port (posts, messages, attachments; it can be told to fail, rate-limit or "lose" a message), a temp ledger location and a fixed clock. Covered this way:
  - folder rules and Unplaced reasons;
  - Customer Post find or create, including archived posts and near-name warnings;
  - Indonesian labels;
  - batching of large Deliveries;
  - idempotency across engine restarts and duplicate files;
  - late photos in an already-uploaded Delivery;
  - Responsible Staff and Courier edits;
  - retry after transient failure, and stop on auth or permission errors;
  - free space only after verification;
  - re-upload of photos missing from Discord;
  - never deleting from Discord.
- **HEIC preparation through the same seam.** A small sample HEIC fixture (and one with a non-default EXIF orientation) goes through an upload pass. The test asserts that the fake received a JPEG with the expected dimensions and orientation, and that the original is untouched.
- **Translation catalogs.** A test asserts that the Indonesian and English catalogs define exactly the same message keys, and that every catalog parses. Another test asserts that each message key the core can emit exists in both catalogs. Translation quality is reviewed by hand.
- **Pure helpers** (Indonesian date format/parse) may get direct table-driven unit tests, since they are deterministic and cheap, but behaviour is primarily covered through the engine.
- **Live Discord tests against a dedicated test server.** The maintainer provides a test-only bot token and its own Discord test server. The server is prepared the way Delivery Staff will set up the real one on first run: the bot is invited with the same permissions as in production, and a category holds the Proof Forum. Nothing is pre-created that the first-run setup would otherwise create.
  - **One contract suite for the Proof Forum port, run against two implementations:** the in-memory fake (always) and the real REST adapter on the test server (when credentials are present). The suite covers listing, creating and finding Customer Posts (including archived ones), posting messages with attachments, editing labels, fetching messages, and the setup-time listing of servers, categories and forums with permission checks. Running the same assertions against both keeps the fake true to Discord, so the many fast engine tests built on the fake can be trusted.
  - **A few live end-to-end engine tests on the same server:** a first-run setup check that finds the prepared category and Proof Forum, reports the bot's permissions as sufficient, and rejects a wrong token. Then one realistic upload pass (a new Customer, a JPEG and a HEIC photo, a second visit's late photos), Responsible Staff edited after upload, and verify plus free space. Rate-limit handling, retries and failure mapping stay in fake-based tests rather than being provoked against Discord.
  - **Credentials only from the environment:** test bot token, test server id and the Proof Forum id. They are never committed or logged. Locally they are exported in the shell. In CI they come from GitHub Actions secrets. When they are missing, the live tests skip with a clear message, so `cargo test` passes for anyone. In the release workflow's verify job on pushes to `dev` and `main`, missing credentials are a failure, not a skip. Pull request runs, which may lack secrets, skip.
  - **Isolation and cleanup:** every live run titles its Customer Posts with a unique run prefix, so runs never collide and production-like names stay readable. The live tests run one at a time to stay within rate limits. A test-only cleanup step, outside the app and its port, deletes test-prefixed posts older than a few days. It needs Manage Threads, a permission the production bot doesn't get. Without it the step is skipped and posts accumulate harmlessly. This doesn't conflict with ADR 0002: the app itself still never deletes from Discord.
  - **Failure-mapping tests for the REST adapter** (rate-limit headers, 401/403/404 mapped to distinct errors) use recorded HTTP responses, since those failures can't be provoked reliably on a live server.
- **Not automated:** the GPUI shell (tray, window lifetime, wizard). It gets a manual checklist on Windows for the items the findings mark "not separately confirmed". The D-Bus `busctl` scripting from the findings can drive the tray on Linux if a check is wanted.
- **CI:** `cargo fmt`, `clippy` and `cargo test` already run in the release workflow. The Windows job adds the `--heic-only` smoke test on the packaged folder.
- **Prior art:** the inline `#[cfg(test)]` tests in the build-info module are the only existing tests. Engine tests go in the crate's integration test directory.

## Out of Scope

- Uploading from staff's personal computers, the central server holding the token, and Google sign-in (ADR 0001's future step). The port keeps this open but nothing is built now.
- Downloading photos from Discord into the Proof Folder, two-way sync, or recreating local folders from Customer Posts (ADR 0002).
- Deleting or editing photos in Discord, apart from editing message labels for Responsible Staff and Courier.
- A mobile app or importing directly from phones; staff keep copying photos to the PC.
- Renaming or merging Customers, or moving a Delivery between Customers, from inside the app.
- Videos and non-photo documents as proof.
- A macOS build.
- Languages other than Indonesian and English, and translating Discord labels or logs.
- Replacing the release zip with an installer or AppImage. That is planned separately; this spec only requires the DLLs to ship with the Windows build.

## Further Notes

- Photos taken directly on staff Samsung phones are still untested for HEIC decoding and orientation (spike findings). The first real-photo run should confirm this, and a sample should become a test fixture.
- The window lifetime behaviours marked "not separately confirmed" on Windows in the spike findings need one manual pass on the office PC.
- How Responsible Staff and Courier are shown in Discord (extra lines in the message label, edited in place) is decided here, not in the glossary or an ADR. Record it with `/domain-modeling` if it holds.
- Before the live tests can run in CI, the maintainer adds the test bot token, test server id and Proof Forum id as GitHub Actions secrets. Granting the test bot Manage Threads, on top of the production permissions, is optional and enables the cleanup step.
- Discord's per-message attachment count and per-file size limits for this bot's server should be read from Discord at runtime where possible, rather than hard-coded.
