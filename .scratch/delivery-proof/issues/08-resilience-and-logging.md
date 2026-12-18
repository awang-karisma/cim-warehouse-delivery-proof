# 08: Resilience and logging

**What to build:** Uploads survive no internet, Discord outages and rate limits: nothing is lost, and the app retries later on its own. Problems that staff must fix stop the uploads with a clear, translated message saying what's wrong: an invalid token, a missing permission, or a deleted Proof Forum. Every pass and error is written to a log file in the app's data folder for the maintainer.

**Blocked by:** 03

**Status:** done

- [x] The real Discord adapter honours Discord's rate-limit headers and retries transient failures (network errors, 5xx) with backoff
- [x] An auth failure, a missing permission and a missing Proof Forum each map to a distinct error that stops the pass and is reported as a message key
- [x] A failed pass leaves every unconfirmed photo Pending, and the next pass picks it up; the engine tests check this with the fake set to fail mid-pass
- [x] Tests against recorded HTTP responses cover rate-limit handling and the 401/403/404 mapping
- [x] The window and tray tooltip show stop-worthy errors in the active language
- [x] An English log file in the app's data folder records passes, uploads and errors, never the bot token, and stays bounded in size

## Comments

Landed on `dev` in `148af5e`, `bc0e742`, `d3321fb` and `b7503a9`.

- **Adapter layer:** every request goes through `DiscordProofForum::send`, which owns rate limits, retries and the error mapping, so new endpoints (the setup wizard's) inherit them by calling `send`. HTTP goes through a public `Transport` trait (production: `ureq`) and waits through an injectable `Sleep`; tests set them with `with_transport` and `with_sleep`.
- **Retries:** network errors and 5xx get 5 attempts with 1, 2, 4 and 8 s backoff (a 503's `Retry-After` is honoured if longer), then `Unavailable`. A 429 waits out `retry_after` up to 5 times; a wait over 60 s is reported as `Unavailable` at once. An empty bucket (`X-RateLimit-Remaining: 0`) is waited out before the next request, not after the last one. The bucket wait is global, not per bucket: simpler and safe for one client, slightly slower.
- **Retried posts are not duplicated:** `post_message` sends a `nonce` derived from the Customer Post, label and photos, with `enforce_nonce`. Discord answers a resent message with the message it already has; a live test (`live_a_resent_message_is_posted_once`) confirms it. Creating a Customer Post has no nonce in Discord's API, so a retry after a lost answer could create a second post with the same title; the engine already uses the oldest post with an exact title. Side effect for verify (13): re-uploading identical content into the same Customer Post within a few minutes may be answered with the existing message.
- **Recorded responses:** `tests/fixtures/discord/*.http`. 401, 403 and the two 404s were recorded from discord.com on 2026-12-18 (cookies and tracing headers removed; no token in them). 429, 5xx and the exhausted-bucket 200 can't be provoked reliably, so they follow Discord's documented shapes.
- **Error mapping:** 401 → `Unauthorized`, 403 → `MissingPermission`, 404 → `NotFound` (except Unknown Message, which `fetch_message` reports as `None`), each never retried. No port change was needed: the three errors already existed with distinct message keys. `EngineError::needs_staff()` separates them (and settings, token, Proof Folder and ledger errors) from errors a later pass may fix on its own.
- **Deviation, deleted Customer Post:** a Customer Post deleted in Discord also answers 404 and shows as "the proof forum or one of its customer posts no longer exists". The engine doesn't yet forget the remembered post and create a new one.
- **Pending for 07:** passes don't yet repeat by themselves; "retries later on its own" relies on 07's watcher and periodic rescan. 07 should read `needs_staff()` to decide whether to keep scheduling passes, and fold the tray "problem" state into its idle/uploading/problem tooltip (`shell::set_upload_problem`).
- **Window and tray:** a problem staff must fix stays at the top of the main window and in the tray tooltip (`tray-tooltip-problem`, cut to the 127 UTF-16 units Windows shows) until a pass succeeds, and follows language changes. Checked on Linux through the GPUI Kit driver and the StatusNotifierItem over D-Bus, with a wrong token and temp config and data folders. Not yet checked on Windows. In the first of four runs the D-Bus tooltip still read "Bukti Kirim" right after the pass; the three runs after that showed the problem, and switching language updated it.
- **Log file:** `warehouse-delivery-proof.log` in the data folder, through the `log` facade (`activity_log::install` in `main`). It keeps this crate's records from Info up and others' from Warn up, and rotates at 1 MiB into one `.log.old`. The token is registered with `activity_log::redact` when the engine is built. The wizard (09) must also call `redact` wherever it reads the token from the credential store.
