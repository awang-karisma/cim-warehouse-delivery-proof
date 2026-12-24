# Spec: Main window redesign

Status: ready-for-agent

## Problem Statement

Bukti Kirim grew one workspace at a time: Pengiriman, Foto Masuk, Supplier Receipts and a Settings tab that re-runs the setup wizard. Each workspace stacks group boxes of its own design. On the office PC's 1366 × 768 screen the window opens at 900 × 720. The Deliveries table is fixed at 320 px. Arrow keys open a Delivery's detail and replace the table. Identity notices sit under the "Unplaced photos" heading as walls of buttons. Upload progress and problems show as text inside one workspace, and a long close-to-tray hint fills the footer. Most Supplier texts are still English, success messages and the current wizard step are red, and the operating-system notifications appear as coming from "Windows PowerShell". Staff are not technical; they need to see at a glance what needs doing, where uploads stand, and how to fix a problem.

The research behind this spec is `.scratch/ui-redesign/research.md`; the decisions below were settled with the maintainer.

## Solution

A new shell built from GPUI Kit components:

- **Sidebar.** A left sidebar lists Perlu Perhatian (with the only count), Foto Masuk, Pengiriman and Penerimaan Barang, with Pengaturan at the bottom.
- **Status bar.** It sits at the bottom of every page and shows each archive's upload progress, with an "Unggah sekarang" button whose dropdown can run only one archive.
- **Stopped uploads.** A stopped upload adds a red banner with a fix button to every page.
- **Perlu Perhatian page.** It gathers every Attention Item, grouped by kind of problem.
- **One archive layout.** Pengiriman and Penerimaan Barang share one layout: a full-height table, and a Delivery's detail opened as a full page with a breadcrumb.
- **Settings page.** A real Settings page with Simpan per page replaces re-running the wizard, which now runs only on first setup.
- **Notifications.** Operating-system notifications go through GPUI Kit, so clicking one opens Perlu Perhatian.
- **Window and theme.** The window opens maximised on Foto Masuk and follows the Windows light or dark theme.

Photo Intake's review screen is decided by a throwaway prototype first.

The work is one spec in three phases:

1. **Quick wins** on the existing screens.
2. **The new shell and screens.**
3. **Photo Intake**, after the prototype.

## User Stories

1. As Delivery Staff, I want the window to open maximised on the office PC's 1366 × 768 screen, so that tables and photos get all the room there is.
2. As Delivery Staff, I want the window to remember its size, position and maximised state, so that it opens the way I left it.
3. As Delivery Staff, I want the app to open on Foto Masuk, so that I start where the day's work starts.
4. As Delivery Staff, I want a left sidebar listing Perlu Perhatian, Foto Masuk, Pengiriman and Penerimaan Barang in work order, with Pengaturan at the bottom, so that I always know where I am and where to go.
5. As Delivery Staff, I want Perlu Perhatian to show how many Attention Items are waiting, and no other page to show a count, so that I see at a glance whether anything needs me without counting the same thing twice.
6. As Delivery Staff, I want one Perlu Perhatian page listing every Attention Item (folder identity problems, similar-name decisions, held photos and Unplaced Photos), grouped by kind of problem, so that I resolve them in one place.
7. As Delivery Staff, I want each Attention Item to say which folder and which archive (Pengiriman or Penerimaan Barang) it belongs to, so that I know what I'm fixing.
8. As Delivery Staff, I want each Attention Item to offer its choices as one control (for example a dropdown of candidate posts and one confirm button), so that I'm not faced with a wall of buttons.
9. As Delivery Staff, I want a status bar at the bottom of every page showing each archive's upload state and progress (photos done of total, current Customer or Supplier and date), so that I know what's happening without opening a workspace.
10. As Delivery Staff, I want an "Unggah sekarang" button in the status bar that uploads both archives, with a dropdown to upload only Pengiriman or only Penerimaan Barang, so that I can push an upload when I need it.
11. As Delivery Staff, I want a stopped upload to show a red banner at the top of every page with the reason and a button that leads to the fix, and the archive's status-bar segment to turn red, so that I can't miss that photos aren't being archived.
12. As Delivery Staff, I want red to mean an error only, so that a success message or the current step never looks like a problem.
13. As Delivery Staff, I want the Pengiriman table to fill the page, so that I see more Deliveries at once.
14. As Delivery Staff, I want Responsible Staff and Courier columns in the Pengiriman table, so that I can see who handled each Delivery.
15. As Delivery Staff, I want moving through the table with the arrow keys to only select a row, and Enter or double-click to open it, so that browsing doesn't throw me into a detail page.
16. As Delivery Staff, I want a Delivery's detail to open as a full page with a breadcrumb (Pengiriman › Customer › date), and Esc or Back to return with the same row still selected and scrolled into view, so that I don't lose my place.
17. As Delivery Staff, I want the detail page to show Customer, date and status at the top with Verify and "Kosongkan ruang…" in its toolbar, then the Responsible Staff and Courier fields, then the gallery, so that everything about a Delivery is on one page.
18. As Delivery Staff, I want Penerimaan Barang to look and work exactly like Pengiriman, so that I only learn one layout.
19. As Delivery Staff, I want an empty table, an unconfigured Penerimaan Barang or a missing folder to say what to do and offer a button that does it (for example "Buka Pengaturan"), so that I'm never stuck on a dead-end sentence.
20. As Delivery Staff, I want every text in the app in Indonesian, including the Penerimaan Barang page, the token field's placeholder and dialog buttons, so that nothing reads in a language I don't use.
21. As Delivery Staff, I want a Pengaturan page with sections (Discord connection, folders, Photo Intake, language and startup, about) and a Simpan button on each, so that I change one thing without walking through setup again.
22. As Delivery Staff, I want to be asked "Simpan perubahan?" with Simpan, Buang and Batal when I leave a settings section with unsaved changes, so that I don't lose or apply changes by accident.
23. As the maintainer, I want the Discord connection (bot token, server, Proof Forum, Supplier Proof Forum) editable on the Pengaturan page, with Simpan running the same token and permission checks as first setup before saving, so that a wrong forum or token is refused before it stops uploads.
24. As the maintainer, I want the setup wizard to run only on first setup, with dropdown pickers, one task per step, raw ids tucked away and a final "Simpan dan mulai", so that a new install is quick and clear.
25. As the maintainer, I want the Photo Intake Folder settings on the Pengaturan page, so that the Foto Masuk page holds only the review work.
26. As Delivery Staff, I want the close-to-tray hint gone from the window, so that the footer shows only what matters.
27. As Delivery Staff, I want operating-system notifications to show as Bukti Kirim and open Perlu Perhatian when clicked, so that a notice takes me straight to what needs fixing.
28. As Delivery Staff, I want the app to follow the Windows light or dark setting, with notice colours readable in both, so that it matches the rest of the PC.
29. As Delivery Staff, I want keyboard shortcuts (Ctrl+F search, F5 rescan, Ctrl+U upload now, Ctrl+1–4 to switch pages, Enter to open, Esc to go back), shown as hints on their buttons, so that I can work quickly without the mouse.
30. As Delivery Staff, I want buttons at least 24 px tall and labels that don't cut off in Indonesian, so that everything is easy to hit and read.
31. As the maintainer, I want a throwaway prototype comparing a group list with a group editor against a tidied single page for Photo Intake, so that the review layout is decided by trying it rather than guessing.
32. As Delivery Staff, I want Photo Intake to show real thumbnails of every photo, HEIC included, appearing one by one while they're made, so that I can group photos by what they show without the window freezing.

## Implementation Decisions

- **Components.** Everything uses GPUI Kit 1.0.0 components (component inventory with source paths in `.scratch/ui-redesign/research.md` §2.2). Only the photo thumbnail grid is hand-built: there is no grid component. The calendar in GPUI Kit's date picker stays in English (no Indonesian locale upstream); the date field itself shows Indonesian dates.
- **Shell.** The shell becomes a `Sidebar` (not collapsible, about 220 px) plus a content area plus a `StatusBar`. Pages, in order: Perlu Perhatian, Foto Masuk, Pengiriman, Penerimaan Barang; Pengaturan sits in the sidebar footer. The `TabBar` in `src/shell/main_window.rs` goes away. Only Perlu Perhatian carries a `Badge` count. The app opens on Foto Masuk.
- **Window.** It opens maximised the first time. Size, position and maximised state are kept in the app's preferences (`src/preferences.rs`), not the database, and restored on the next start. If the saved position no longer fits a screen, the window opens maximised again.
- **Status.** The status bar holds one segment per configured archive, driven by the existing `Uploader` entities in `src/shell/uploads.rs` (state, progress, problem). "Unggah sekarang" is a `DropdownButton`: the main click runs both archives, and its menu runs one. A stopped upload (`Shell::upload_problems`) shows an `Alert::error` banner at the top of the content area on every page, with a fix button such as "Buka Pengaturan" or "Coba lagi". It can't be closed while the problem lasts. The tray tooltip is unchanged. The close-to-tray hint is removed.
- **Perlu Perhatian page.** It is a new page that collects Attention Items from both archives' identity attention (`src/shell/attention.rs`), similar-name warnings, held photos (`src/photo_organizer.rs`) and Unplaced Photos from both archives' scans. Items are grouped by kind of problem, each card naming its folder and archive. The existing resolution operations (`UploadEngine` rename, restore, relink, acknowledge, similar-name decisions; organizer held-photo review) are reused unchanged; only where they're shown changes. Workspace pages no longer show notices inline.
- **Archive layout.** Pengiriman and Penerimaan Barang share one archive layout, parameterised by archive as `DeliveriesView::new_supplier` is today. The table fills the content height and gains Responsible Staff and Courier columns (read through `UploadEngine::delivery_details`). Selection and opening are separate: arrow keys select, while Enter or double-click opens.
- **Detail page.** The detail is a full page with a `Breadcrumb` that replaces the table; Esc or Back restores the table with the same selection and scroll position. The page is stacked: a header with Customer, date and status and a toolbar with Verify and "Kosongkan ruang…", then the Staff and Courier editor (Customer archive only), then the gallery. The existing sections (`details_editor.rs`, `gallery_view.rs`, `free_space_view.rs`) are kept and arranged, not rewritten.
- **Empty states.** They use `Empty` with an action button: no Deliveries yet, Penerimaan Barang not configured ("Buka Pengaturan"), and folders missing.
- **Settings.** A Pengaturan page built from GPUI Kit's `Settings` / `SettingPage` / `SettingGroup` components, with these sections:
  - Discord connection
  - Folders (Proof Folder, Supplier Folder)
  - Photo Intake (Photo Intake Folder and its settings, moved out of the Foto Masuk page)
  - Language and startup
  - About

  Each section has its own Simpan; leaving a section with unsaved changes opens an `AlertDialog` with Simpan, Buang and Batal. The Discord section edits the fields directly. Its Simpan runs the same token, server and permission checks the setup wizard runs (`src/setup.rs`), for the Supplier Proof Forum too, and saves nothing if a check fails. The token stays in the OS credential store and is registered with `activity_log::redact`.
- **Setup wizard.** It runs only when the app isn't set up (`setup::needs_setup`). It gets `Select` pickers for server and forums, one task per step, raw ids behind a `Collapsible`, non-red success messages, and a final "Simpan dan mulai".
- **Notifications.** Operating-system notifications move from `notify_rust` to GPUI Kit's `Notification` with system delivery. The app calls `App::set_app_identity` at startup, and clicking a notification opens Perlu Perhatian. The existing rules for when to notify and the modal fallback (`src/shell/attention.rs`) are kept.
- **Theme.** It follows the system appearance (`Theme::sync_system_appearance`). Danger red is used only for errors; success uses the success colour, and the current wizard step uses the accent. Buttons are at least `Small` (24 px), and widths are flexible so Indonesian labels don't cut off.
- **Shortcuts.** Ctrl+F focuses the table's search, F5 rescans, Ctrl+U runs "Unggah sekarang", Ctrl+1–4 switch pages in sidebar order, Enter opens the selected row, and Esc goes back. Hints are shown with `Kbd` on the buttons and in tooltips.
- **Language.** All UI text is Indonesian in `locales/id.ftl` and English in `locales/en.ftl`, including the Supplier texts that are still English and the token placeholder. GPUI Kit dialogs and pickers get explicit Indonesian texts. The names are Penerimaan Barang (Supplier Receipts), Perlu Perhatian (Attention Items) and Foto yang belum ditempatkan (Unplaced Photos), as in `GLOSSARY.md`. Labels posted to Discord don't change.
- **Photo Intake (phase 3).** A throwaway prototype on a `prototype/photo-intake-review` branch compares two layouts at a 1366 × 768 window on Linux:
  - (A) a group list beside the selected group's editor;
  - (B) today's single scrolling page, tidied.

  Both use a "Pindahkan ke ▾" menu, split and merge. The maintainer looks at it and decides; the Photo Intake ticket is written after that. Thumbnails are real for every photo, HEIC included: made off the UI thread, downscaled, kept in memory and shown as they're ready.

## Testing Decisions

- **Logic out of views.** Logic stays out of GPUI views wherever it can, and is unit-tested:
  - collecting and grouping Attention Items;
  - which status and banner to show for each archive's state;
  - the "Unggah sekarang" choice;
  - restoring a saved window position, including one that no longer fits a screen;
  - the unsaved-changes rule in Settings;
  - the Discord section's check-then-save, against the fake Proof Forum;
  - which row the table returns to after the detail;
  - keyboard shortcut to action.
- **Existing tests stay green.** Engine and organizer behaviour don't change, so the existing tests keep passing unchanged.
- **Real window.** Each ticket that changes a screen is checked in the real window with the `driver` feature (README "Checking the GUI"). It is checked at a 1366 × 768 window in both languages and both themes where the ticket touches colour. Windows behaviour (notifications, theme, maximised start) is a manual check on the office PC.
- **Translation.** Every new string has a key in both catalogs; the existing catalog test catches a missing key.

## Out of Scope

- Changing what the engine, ledger, identity or organizer do. This redesign changes how they're presented, not their rules.
- Tray icon variants and tray menu changes (outside GPUI Kit).
- An Indonesian locale for GPUI Kit's calendar.
- A Photo Intake redesign before the prototype has been looked at.
- Collapsing the sidebar, or layouts for screens smaller than 1366 × 768.

## Further Notes

- **Phases.** Phase 1 is tickets 01–03, phase 2 is tickets 04–10, and phase 3 is ticket 11 (the prototype) and the Photo Intake ticket that follows it.
- **ADR.** No ADR was written. None of these decisions is hard to reverse.
