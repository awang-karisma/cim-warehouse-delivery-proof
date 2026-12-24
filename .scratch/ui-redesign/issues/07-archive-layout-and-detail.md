# 07: Shared archive layout and full-page detail

**What to build:** Pengiriman and Penerimaan Barang share one layout, and a Delivery's detail opens as a full page with a breadcrumb, stacked: header with status and the Verify and Kosongkan ruang toolbar, then Responsible Staff and Courier, then the gallery. Esc or Back returns to the table.

**Blocked by:** 02, 04

**Status:** ready-for-agent

- [ ] Pengiriman and Penerimaan Barang are one archive layout parameterised by archive; the nested group boxes in `src/supplier_view.rs` are gone
- [ ] The detail replaces the table as a full page with a `Breadcrumb` (Pengiriman › Customer › date); Esc or Back returns to the table with the same row selected and scrolled into view
- [ ] The detail page is stacked: header with Customer, date and status and a toolbar with Verify and "Kosongkan ruang…"; then the Staff and Courier editor (Pengiriman only); then the gallery
- [ ] "Kosongkan ruang…" asks with an `AlertDialog` stating the photo count and size
- [ ] The existing sections in `src/deliveries/details_editor.rs`, `gallery_view.rs` and `free_space_view.rs` are reused
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768 for both archives
