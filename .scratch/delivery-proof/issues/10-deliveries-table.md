# 10: Deliveries table

**What to build:** The main window shows a table of Deliveries:
- Customer
- Delivery Date
- photo count
- Pending count
- status: all uploaded, Pending, or error

Staff can sort and filter by Customer and Delivery Date, and open a Delivery's Customer Post in Discord from its row.

**Blocked by:** 01, 03

**Status:** done

- [x] The table lists every Delivery from the latest scan, with the columns above; Delivery Dates are shown in the active language's date format
- [x] Sorting works on Customer and Delivery Date, and a filter narrows the table by Customer name and by date range
- [x] Each row has an action that opens the Customer Post in the browser; Deliveries never uploaded have no link
- [x] The table refreshes after each scan and upload pass
- [x] Selecting a row opens a Delivery detail view; tickets 11–13 add to it
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- **Landed on `dev` in `e0d2058` and `13c85a6`.** The table and detail view live in `src/deliveries/` (`mod.rs` holds the plain rows, status, sort and filter functions with unit tests; `table_view.rs` and `detail_view.rs` are the GPUI views). The main window only gains a "Deliveries" section, and `UploadNowView` emits `UploadPassFinished` so the table rescans after every pass. A "Scan again" button rescans on demand; ticket 07's automatic passes should emit the same event.
- **Engine interface:** `DeliveryScan::customer_post_url` (set only once a photo of that Delivery is uploaded), `ProofForum::customer_post_url` (`https://discord.com/channels/<server>/<post>`, built from ids with no Discord call) and `EngineError::delivery()`, naming the Delivery a failed pass stopped at. That is where the "error" status comes from: the row shows Error while that Delivery still has Pending Photos, until the next pass. The error is not kept across restarts.
- **Deviation:** a fourth status, "No photos", for an empty Delivery Folder, which would otherwise show as "all uploaded".
- **Defaults:** newest Delivery Date first. Sorting is by the column's sort icon (GPUI Kit cycles descending, ascending, off; off means the scan order, Customer then date). The Customer filter matches part of the name, ignoring case. The date range is inclusive and uses GPUI Kit's range DatePicker.
- **Not translated by us:** GPUI Kit's own text (calendar month and weekday names, the "Sort by …" accessibility label) has no Indonesian in GPUI Kit 1.0.0, so the calendar shows English names in the Indonesian UI.
- **Window:** the default size grew to 900×720 and the main window scrolls, to fit the table.
- **Checked by hand on Linux (Hyprland)** with the `driver` feature, against a copy of the real test setup (copied settings, ledger and Proof Folder plus extra Deliveries): the columns and counts, Indonesian and English dates after a language switch, the Customer sort, the Customer filter, the date range and clearing it, the row link opening the right Customer Post URL without opening the detail view, the detail view and its link and Back button, "Scan again", and the Error status after a pass that failed (invalid token, HTTP 401). Not checked on Windows.
