# 02: Deliveries table: select, open and columns

**What to build:** The Pengiriman and Penerimaan Barang table fills the page, shows Responsible Staff and Courier, only selects a row with the arrow keys and opens it with Enter or double-click, and shows empty states that say what to do with a button that does it.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] The table fills the available height instead of the fixed 320 px (`src/deliveries/table_view.rs`)
- [ ] Arrow keys and a single click only select a row; Enter or double-click opens the Delivery's detail
- [ ] Returning from the detail keeps the same row selected and scrolled into view
- [ ] Pengiriman shows Responsible Staff and Courier columns read through `UploadEngine::delivery_details`; Penerimaan Barang has no such columns
- [ ] An empty table, an unconfigured Penerimaan Barang and a missing folder each show an `Empty` state with a message and an action button (for example "Buka Pengaturan")
- [ ] Ctrl+F focuses the table's search and F5 rescans, with `Kbd` hints
- [ ] The select-versus-open rule and the return-to-row rule are unit-tested outside the view
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768
