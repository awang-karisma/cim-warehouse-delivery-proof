# 03: First upload, end to end (tracer bullet)

**What to build:** Delivery Staff put JPEG Proof Photos in `<Proof Folder>/<Customer name>/<YYYY-MM-DD>/` and click "Upload now" in the window. The Pending Photos of each valid Delivery Folder appear in the Proof Forum, in the Customer Post titled exactly with the Customer's name. The app finds that post, including archived ones, or creates it if none exists. The photos go up as a message labelled with the Delivery Date in Indonesian (e.g. "17 Desember 2026"). Running it again, even after a restart, uploads nothing new.

This ticket builds the core of the spec:
- the upload engine, which is the single public entry point the window calls;
- the Proof Forum port, which holds all Discord access (ADR 0001);
- the in-memory fake;
- the real Discord REST adapter (bot token, no gateway);
- the record of uploaded photos (the upload ledger);
- the hand-written Indonesian date formatter and parser.

Settings (Proof Folder, server, Proof Forum) come from a temporary config file in the app's config folder; ticket 09 replaces it with the wizard. The bot token comes from an environment variable for now. The window wiring is a single "Upload now" button and a result line, so this ticket doesn't need 01; if 01 has landed, put the button in its window.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A scan of the Proof Folder finds valid Delivery Folders (exactly `<Customer>/<YYYY-MM-DD>/`, a real calendar date) and their JPEG and PNG Proof Photos; anything else is simply not uploaded (ticket 04 reports it)
- [ ] An upload pass finds the Customer Post by exact title, searching active and archived posts, or creates it, then posts the Delivery's Pending Photos in one message labelled with the Indonesian Delivery Date
- [ ] The Indonesian date formatter and parser round-trip every month ("1 Januari 2026" … "31 Desember 2026", no leading zero on the day), with table-driven tests
- [ ] The upload ledger (kept in the app's data folder, not the Proof Folder) records each uploaded photo by Customer, Delivery Date and content hash, with its message and attachment ids. It is written only after Discord confirms the message, so a second pass or a restart uploads nothing again
- [ ] Engine errors are message keys with arguments, not text; the window shows them through the translation system if 01 has landed
- [ ] One set of Proof Forum port tests runs against the in-memory fake every time
- [ ] The same tests run against the real adapter on the live test server when the test bot token, test server id and Proof Forum id are in the environment, and skip with a clear message otherwise
- [ ] Engine tests use a temporary Proof Folder, the fake, a temporary ledger and a fixed clock, and check what lands in Discord: posts, labels and attachments
- [ ] The live tests title their Customer Posts with a unique run prefix and run one at a time
- [ ] Manual: one real upload to the test server shows the photo in the right Customer Post with the right label. If no test bot exists yet, remind the maintainer to create the test bot token and test server first
