# 03: Colours, sizes and Windows theme

**What to build:** Red means an error only, buttons are big enough to hit, labels don't cut off in Indonesian, and the app follows the Windows light or dark setting.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Success messages use the success colour, never danger (`src/setup.rs`), and the current wizard and Photo Intake step uses the accent colour, not a red border (`src/photo_organizer_view.rs`)
- [ ] No button is smaller than GPUI Kit's `Small` size (24 px); the `xsmall` suggestion buttons in `src/deliveries/details_editor.rs` are replaced
- [ ] Fixed widths that cut off Indonesian labels are made flexible
- [ ] The app follows the system light or dark appearance (`Theme::sync_system_appearance`) and updates when it changes
- [ ] Notice, status and banner colours are readable in both themes
- [ ] Checked in the real window in both themes and both languages at 1366 × 768; the Windows theme follow is a manual check on the office PC
