# 12: Photo Intake review as a group list beside an editor

**What to build:** The Foto Masuk review becomes layout A from the prototype (`examples/photo_intake_review.rs` on the `prototype/photo-intake-review` branch). A list of Photo Review Groups sits on the left, and the selected group's editor on the right. Each group shows real thumbnails, HEIC included, made off the UI thread.

**Blocked by:** 08 (it moves the Photo Intake Folder settings off the Foto Masuk page, in the same file)

**Status:** ready-for-agent

- [ ] The review in `src/photo_organizer_view.rs` shows a list of Photo Review Groups about 270 px wide. Each row shows the time range, Customer (or "belum ada Pelanggan"), date, photo count, Responsible Staff and a status `Tag` (Siap, Peringatan, Belum lengkap).
- [ ] Selecting a group shows its editor beside the list: a Customer `Combobox`, a `DatePicker`, a Responsible Staff `Select`, that group's warnings, and its thumbnail grid.
- [ ] The arrow keys move through the group list, and the first group that isn't ready is selected when the review opens.
- [ ] Photos can be selected in the grid; "Pindahkan ke ▾" moves them to another group, and "Pisahkan di sini" and "Gabung dengan grup berikutnya" split and merge, using the existing organizer operations unchanged.
- [ ] Thumbnails are real for every photo, HEIC included (`src/heic.rs`, as `src/deliveries/gallery_view.rs` does), made off the UI thread, downscaled, kept in memory, and shown as they're ready, so the window never freezes.
- [ ] The steps, blockers and session controls (`session_steps`, `session_blockers`, `session_controls`) stay reachable above or beside the list. The Held Photos review (`open_held_review`) still works from Perlu Perhatian.
- [ ] The list's row summary and status, and the selection rules, are plain functions with unit tests.
- [ ] Every new piece of UI text exists in both catalogs.
- [ ] Checked in the real window at 1366 × 768 with a temp Photo Intake Folder of real JPEG and HEIC photos.
