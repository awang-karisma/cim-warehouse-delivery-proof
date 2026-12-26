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

**Status:** done

- [x] A scan of the Proof Folder finds valid Delivery Folders (exactly `<Customer>/<YYYY-MM-DD>/`, a real calendar date) and their JPEG and PNG Proof Photos; anything else is simply not uploaded (ticket 04 reports it)
- [x] An upload pass finds the Customer Post by exact title, searching active and archived posts, or creates it, then posts the Delivery's Pending Photos in one message labelled with the Indonesian Delivery Date
- [x] The Indonesian date formatter and parser round-trip every month ("1 Januari 2026" … "31 Desember 2026", no leading zero on the day), with table-driven tests
- [x] The upload ledger (kept in the app's data folder, not the Proof Folder) records each uploaded photo by Customer, Delivery Date and content hash, with its message and attachment ids. It is written only after Discord confirms the message, so a second pass or a restart uploads nothing again
- [x] Engine errors are message keys with arguments, not text; the window shows them through the translation system if 01 has landed
- [x] One set of Proof Forum port tests runs against the in-memory fake every time
- [x] The same tests run against the real adapter on the live test server when the test bot token, test server id and Proof Forum id are in the environment, and skip with a clear message otherwise
- [x] Engine tests use a temporary Proof Folder, the fake, a temporary ledger and a fixed clock, and check what lands in Discord: posts, labels and attachments
- [x] The live tests title their Customer Posts with a unique run prefix and run one at a time
- [x] Manual: one real upload to the test server shows the photo in the right Customer Post with the right label. If no test bot exists yet, remind the maintainer to create the test bot token and test server first

## Comments

Landed on `dev` in `755dc19`, `31dc2fb` and `91d54ac`; the first real upload is recorded in `fc5f513`.

- Earlier note, resolved on 2026-12-18 (see "Verified on 2026-12-18" below): **Pending, manual real upload:** not done. No test bot exists yet. The maintainer must first create the test-only bot token and the test Discord server (bot invited with production permissions, a category holding an empty forum channel as the Proof Forum). Then, with `settings.json` and `BUKTI_KIRIM_DISCORD_TOKEN` set (see README), click "Upload now" and check that the photo shows in the right Customer Post with the right label.
- Earlier note, resolved on 2026-12-18 (see below): **Live contract tests not yet run against Discord:** the suite in `tests/proof_forum_contract.rs` passes against the fake. Its live half skips until `BUKTI_KIRIM_TEST_DISCORD_TOKEN`, `BUKTI_KIRIM_TEST_SERVER_ID` and `BUKTI_KIRIM_TEST_PROOF_FORUM_ID` are set. The adapter's HTTP path was checked against discord.com with a bogus token: list, create and post all map to `Unauthorized`. Through the window (GPUI Kit driver) the result line showed `upload-error-unauthorized`. Two assumptions only the live run can confirm: posting into an archived Customer Post unarchives it, and the test helper may archive a post the bot created (thread owner, no Manage Threads).
- **Translation:** 01 hadn't landed, so `UploadNowView::untranslated` shows raw keys with their arguments (e.g. `upload-result-uploaded (photos=2, deliveries=1)`). `UploadNowView::new` takes a `Translate` function for 01 to pass in. `notice::keys::ALL` lists every key the core and the view emit, with each key's arguments documented. 01's catalogs need entries for them. 01's `Message` type has numeric args for plurals, but `Notice` args are strings. When merging, convert `Notice` to `Message` (the `photos` and `deliveries` counts are numbers).
- **Folders:** settings and ledger use the same app folder as 01 (`warehouse-delivery-proof` under the OS config and data folders).
- **Ahead of later tickets, minimal versions:** future-dated Delivery Folders are skipped. Hidden files are ignored. Customer names over 100 characters are skipped (04 reports them). Messages are split at 10 photos (Discord's limit; splitting by size is 05). Identical copies in one Delivery go up once. HEIC is not yet a Proof Photo (06). Rate limits: 429 `retry_after` is honoured and exhausted buckets are waited out, but there is no backoff on 5xx or network errors yet (08).
- **Customer Post lookup:** the ledger remembers each Customer's post id. Otherwise the engine lists the active and archived posts once per pass and uses the oldest exact-title match, or creates the post with the Customer name as its first message.
- **Ledger:** `upload-ledger.json`, written atomically (temp file and rename). A corrupt ledger is an error (`upload-error-ledger`), never treated as empty, so it can't cause a mass re-upload.
- **Not built here:** progress events and the "settled file" quiet period from the spec. Both belong with automatic uploads (07).
- **Merged with 01 (`2e69d7b`, `91d54ac`):**
  - The view now sits in the main window's "Upload" section and renders through the shell's translation. `untranslated` and `run_standalone` are removed.
  - `Notice` arguments are typed: `.arg()` for text and `.count()` for numbers, which reach Fluent as numbers for plurals.
  - Both catalogs define every key in `notice::keys::ALL`, and an i18n test checks it.
- **Verified on 2026-12-18:**
  - With the test bot invited to the test server, all 12 Proof Forum contract tests pass, the 6 live ones included. This confirms that posting into an archived Customer Post works.
  - The maintainer ran the app and clicked "Upload now". The 6 photos in `Puskesmas Ubung/2026-12-17/` appeared in Discord.
