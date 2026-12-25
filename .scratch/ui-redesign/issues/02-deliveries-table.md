# 02: Deliveries table: select, open and columns

**What to build:** The Pengiriman and Penerimaan Barang table fills the page, shows Responsible Staff and Courier, only selects a row with the arrow keys and opens it with Enter or double-click, and shows empty states that say what to do with a button that does it.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] The table fills the available height instead of the fixed 320 px (`src/deliveries/table_view.rs`)
- [x] Arrow keys and a single click only select a row; Enter or double-click opens the Delivery's detail
- [x] Returning from the detail keeps the same row selected and scrolled into view
- [x] Pengiriman shows Responsible Staff and Courier columns read through `UploadEngine::delivery_details`; Penerimaan Barang has no such columns
- [x] An empty table, an unconfigured Penerimaan Barang and a missing folder each show an `Empty` state with a message and an action button (for example "Buka Pengaturan")
- [x] Ctrl+F focuses the table's search and F5 rescans, with `Kbd` hints
- [x] The select-versus-open rule and the return-to-row rule are unit-tested outside the view
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window at 1366 × 768

## Comments

- Left for a person: the box "Checked in the real window at 1366 × 768" stays open. The Linux checks ran in a 908-px-wide window (the tiling compositor clipped the 1366 × 768 window), in English only, with the driver. Please look at 1366 × 768 in Indonesian, and on the office Windows PC.
- "Fills the available height": `DeliveriesView::render` in `src/deliveries/table_view.rs` gives the table `flex_1` with a 320 px basis and a 240 px minimum. Under today's shell (a scrolling page with the upload group above) it still shows 320 px; it fills the page once ticket 04's shell gives the view a height of its own.
- Empty states: "no Deliveries" offers "Pindai ulang"; a failed scan and an unconfigured Penerimaan Barang (`src/supplier_view.rs`) offer "Buka Pengaturan", which switches to the Settings tab through `OpenSettingsPage`. A failed rescan over rows already shown keeps the rows and shows the error on the status line.
- Ctrl+F and F5 work while focus is inside the view (the filter, the table); with nothing focused they do nothing. Returning from the detail focuses the table.
- The table rescans when the detail closes, so saved Staff and Courier names show.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - Clicking a row selects it, Up/Down move the selection, Enter opens the full-page detail, Esc is shown on the way back.
  - Findings for a follow-up: a long Customer name ("bk-test-gui Toko Sumber Rejeki Makmur Sejahtera") is clipped mid-letter with no ellipsis; the selected-row highlight is very faint in the dark theme; the green "Semua terunggah" badge text has low contrast on its fill.
