# 14: Live Discord tests required in CI

**What to build:** The live Discord tests (the Proof Forum port tests from 03 and the live setup and end-to-end tests) run in CI against the dedicated test server. They are required on pushes to `dev` and `main`, so a release can't ship with a broken Discord integration, and skip on pull requests. A test-only cleanup step keeps the test server tidy.

**Blocked by:** 03, 09

**Status:** ready-for-agent

- [ ] Human prerequisite (maintainer):
  - create a new test-only bot and token;
  - set up a test server prepared as staff would on first setup: the bot invited with production permissions (plus optional Manage Threads), and a category with an empty forum channel;
  - add the test bot token, test server id and Proof Forum id as GitHub Actions secrets, under the names this ticket chooses
- [ ] The release workflow's verify job runs the live tests one at a time; on pushes to `dev` and `main`, missing credentials fail the job; on pull requests the live tests skip
- [ ] A live end-to-end engine test covers:
  - a new Customer, with a JPEG and a HEIC photo;
  - a second visit's late photos;
  - setting the Responsible Staff after upload;
  - verifying, then freeing space
- [ ] A test-only cleanup step, outside the app and its port, deletes test-prefixed Customer Posts older than a few days when the bot has Manage Threads, and is skipped otherwise
- [ ] Tokens never appear in logs or test output
- [ ] The README documents the secret names and how to prepare the test server
