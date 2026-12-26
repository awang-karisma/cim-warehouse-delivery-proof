# 11: Zoomable photo preview in the Organization Session

**What to build:** During an Organization Session, staff can open any photo of the selected Photo Review Group full size and zoom into it, so a document photographed with a Delivery (surat jalan, faktur, tanda terima) can be read before a Customer is assigned. The thumbnails are too small to read.

**Blocked by:** None.

**Status:** ready-for-human

- [x] Each photo tile has a magnifier button, and a double-click on a tile opens the preview without changing which photos are picked.
- [x] The preview covers the review and shows the photo at full resolution (up to 4096 px on its longest side, HEIC included, the right way up), decoded off the UI thread; nothing is written to disk.
- [x] Zoom with Ctrl+scroll about the pointer, the − / + buttons and keys, Fit (`0`), and 100% (`1`); a double-click on the photo toggles 100% at that point and Fit. Zoom stops at fit and at 800%.
- [x] Move a zoomed photo by dragging or plain scrolling; it never leaves a gap at an edge, and a photo narrower than the viewport stays centred.
- [x] Step through the group's photos with ← / → or the arrow buttons; Esc or Tutup closes it, and it closes by itself when the group or the session changes.
- [x] New strings have keys in both `locales/id.ftl` and `locales/en.ftl`.

## Comments

- Zoom and pan math is GPUI-free in `src/photo_zoom.rs` with unit tests; the decode is `thumbnail::preview` (tests in `src/thumbnail.rs`); the overlay is `PhotoPreview` in `src/photo_preview_view.rs`, opened from `PhotoOrganizerView::open_preview`. The photo goes to GPUI as raw pixels (`RenderImage`), not a re-encoded JPEG, so small text stays sharp, and its texture is freed on close or photo change.
- Checked on Linux in the real window with the `driver` feature: magnifier and tile double-click open the preview (the pick stays unchanged), double-click on the photo zooms to readable 100% at the pointer, drag and plain scroll move it, `+` steps the zoom, → shows the next photo at Fit, Esc closes back to the session.
- Left for a person: Ctrl+scroll zoom (the driver can't hold a modifier while scrolling), a trackpad, and the whole preview on the office Windows PC, including a large HEIC photo.
- The Held Photos review opens the same session view, so the preview works there too; not checked in the window.
