# 04: Unplaced Photos

**What to build:** The window lists every Unplaced Photo with a plain reason, so staff can move it into a valid Delivery Folder. Unplaced Photos are never uploaded. Files that aren't photos are ignored entirely. Staff also get a warning when a Customer folder name differs from an existing Customer Post only by case or spacing, so they don't create a duplicate Customer Post by accident.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Unplaced reasons are reported for each of these: a photo at the root of the Proof Folder; a photo directly in a Customer folder; a photo in a folder that isn't `YYYY-MM-DD`; an impossible date (e.g. 2026-02-30); a date after today in the company's timezone; a photo nested deeper than a Delivery Folder; a Customer name longer than Discord's post-title limit
- [ ] Unplaced Photos are never uploaded, which the engine tests check against the fake
- [ ] Videos, documents, hidden files and OS thumbnail files (`Thumbs.db`, `.DS_Store`, `desktop.ini`) are ignored, neither uploaded nor listed
- [ ] Photo extensions are matched case-insensitively (`.JPG`, `.heic`)
- [ ] A Customer folder that matches an existing Customer Post's title only ignoring case or whitespace gets a warning naming both; nothing is merged automatically
- [ ] The window has an Unplaced Photos view listing the path and reason, refreshed after each scan
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
