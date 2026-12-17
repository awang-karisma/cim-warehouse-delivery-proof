# 08: Resilience and logging

**What to build:** Uploads survive no internet, Discord outages and rate limits: nothing is lost, and the app retries later on its own. Problems that staff must fix stop the uploads with a clear, translated message saying what's wrong: an invalid token, a missing permission, or a deleted Proof Forum. Every pass and error is written to a log file in the app's data folder for the maintainer.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] The real Discord adapter honours Discord's rate-limit headers and retries transient failures (network errors, 5xx) with backoff
- [ ] An auth failure, a missing permission and a missing Proof Forum each map to a distinct error that stops the pass and is reported as a message key
- [ ] A failed pass leaves every unconfirmed photo Pending, and the next pass picks it up; the engine tests check this with the fake set to fail mid-pass
- [ ] Tests against recorded HTTP responses cover rate-limit handling and the 401/403/404 mapping
- [ ] The window and tray tooltip show stop-worthy errors in the active language
- [ ] An English log file in the app's data folder records passes, uploads and errors, never the bot token, and stays bounded in size
