# 07: Shared archive layout and full-page detail

**What to build:** Pengiriman and Penerimaan Barang share one layout, and a Delivery's detail opens as a full page with a breadcrumb, stacked: header with status and the Verify and Kosongkan ruang toolbar, then Responsible Staff and Courier, then the gallery. Esc or Back returns to the table.

**Blocked by:** 02, 04

**Status:** ready-for-human

- [x] Pengiriman and Penerimaan Barang are one archive layout parameterised by archive; the nested group boxes in `src/supplier_view.rs` are gone
- [x] The detail replaces the table as a full page with a `Breadcrumb` (Pengiriman › Customer › date); Esc or Back returns to the table with the same row selected and scrolled into view
- [x] The detail page is stacked: header with Customer, date and status and a toolbar with Verify and "Kosongkan ruang…"; then the Staff and Courier editor (Pengiriman only); then the gallery
- [x] "Kosongkan ruang…" asks with an `AlertDialog` stating the photo count and size
- [x] The existing sections in `src/deliveries/details_editor.rs`, `gallery_view.rs` and `free_space_view.rs` are reused
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window at 1366 × 768 for both archives

## Comments

- Both archives share `archive_page` in `src/archive_layout.rs`; `src/supplier_view.rs` no longer nests group boxes. The upload block above the table is left for the status-bar ticket and hides while a detail page is open.
- The detail (`src/deliveries/detail_view.rs`) is a full page with a `Breadcrumb` built from `breadcrumb_parts`; Esc (`GoBack`, skipped while a dialog is open, `esc_goes_back`) and the Back button return to the table with the row selected. "Kosongkan ruang…" confirms in an `AlertDialog` opened from `src/deliveries/free_space_view.rs`.
- Checked in the real window at 1366 × 768 in English and Indonesian, on both archives, with the fake Proof Forum: page shows with the table focused (Ctrl+F, F5 work), arrows select, Enter opens, Esc closes the dialog first and then the page, Back returns to the same row.
- Left for a person: look at the pages on the office Windows PC (light theme as well; only the dark theme was seen on Linux). The Unplaced Photos and notice blocks below the table are still inline until the Perlu Perhatian ticket moves them; until then the page scrolls when they are long.
- Linux real-window check, 2026-12-25 (continued), at 1366 × 768 against the live test bot and test server, a temp Photo Intake Folder of 20 JPEG and 2 HEIC photos plus a copy of one JPEG, and a local, uncommitted stand-in for the credential store:
  - Pengiriman and Penerimaan Barang (not set up: "Arsip pemasok belum diatur" with "Buka Pengaturan") looked right in the light theme too. Long Customer names in the table still clip without "…" (ticket 01).
