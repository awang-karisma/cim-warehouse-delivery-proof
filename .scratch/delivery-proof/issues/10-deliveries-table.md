# 10: Deliveries table

**What to build:** The main window shows a table of Deliveries:
- Customer
- Delivery Date
- photo count
- Pending count
- status: all uploaded, Pending, or error

Staff can sort and filter by Customer and Delivery Date, and open a Delivery's Customer Post in Discord from its row.

**Blocked by:** 01, 03

**Status:** ready-for-agent

- [ ] The table lists every Delivery from the latest scan, with the columns above; Delivery Dates are shown in the active language's date format
- [ ] Sorting works on Customer and Delivery Date, and a filter narrows the table by Customer name and by date range
- [ ] Each row has an action that opens the Customer Post in the browser; Deliveries never uploaded have no link
- [ ] The table refreshes after each scan and upload pass
- [ ] Selecting a row opens a Delivery detail view; tickets 11–13 add to it
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
