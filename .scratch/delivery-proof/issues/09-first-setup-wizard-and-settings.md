# 09: First-setup wizard and settings

**What to build:** On first launch, a step-by-step wizard configures the app with no file editing. The steps are:
1. Choose the language.
2. Choose the Proof Folder with the OS folder picker.
3. Paste the bot token, checked immediately.
4. Invite the bot to the company server. The wizard opens Discord's invite page in the browser, with exactly the permissions the app needs. It also shows the link to copy, for someone else with "Manage Server" to open. It waits until the bot has joined a server. Skipped when the bot is already in a server.
5. Choose the server, category and Proof Forum from lists fetched from Discord, with a warning if the bot lacks the permissions it needs.
6. Choose whether to start with the computer.

The bot token is stored in the OS credential store. A settings screen lets staff change any of this later. The temporary config file and environment token from ticket 03 are replaced.

**Blocked by:** 01, 03

**Status:** done

- [x] The wizard opens on first launch, or whenever settings are incomplete, and the upload pass doesn't run until setup is complete
- [x] The language step comes first and switches the wizard's language immediately
- [x] The Proof Folder is chosen with the OS folder picker
- [x] A wrong token is rejected at its step with a clear message
- [x] The invite step builds the invite link from the bot's application id: scope `bot`, with the production permissions View Channel, Send Messages, Send Messages in Threads, Create Public Threads, Attach Files and Read Message History.
- [x] The invite step opens the link in the default browser and also shows it to copy.
- [x] The invite step checks Discord every few seconds and moves on automatically once the bot appears in a server. A "Check again" button is also offered.
- [x] The invite step explains what to do when the bot is private ("Public Bot" off), since then only its owner can invite it.
- [x] If the bot is already in at least one server, the invite step is skipped. The server list offers "Invite to another server", which reopens the same link.
- [x] A permission warning on the chosen Proof Forum offers the invite link again, to grant the missing permissions.
- [x] The server, category and Proof Forum lists come from Discord through the Proof Forum port
- [x] Missing permissions (view, create posts, send messages, attach files, read history) are reported before the wizard finishes
- [x] Start-on-boot registers the app to start with `--start-hidden` on Windows and Linux, and unregisters it when turned off
- [x] The token is kept in the OS credential store, never in the Proof Folder, the config file or the log
- [x] The settings screen edits every wizard choice; changing the token or the Proof Forum re-runs the relevant checks
- [x] The main window exposes a start-on-boot toggle that persists the choice and unregisters autostart when disabled
- [x] The temporary config file and environment token from 03 are removed
- [x] Live setup test on the test server, skipped without credentials: the prepared category and Proof Forum are found, permissions are reported sufficient, and a wrong token is rejected, and the invite link carries the expected application id and permissions
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Implemented incomplete-settings detection, credential-only production loading, automatic invite polling, private-bot guidance, re-invite actions, invite-to-another-server action, category persistence, a settings editor entry point, and token/forum rechecks before save. Start-on-boot registration was already present on `dev` and remains wired through setup and settings toggle.
- Verified with `cargo fmt --all`, `cargo check --all-targets`, and `cargo test` (122 passed across 9 suites). Live setup remains skipped because no test-server credentials were available in this environment.
- Remaining: credentialed live setup contract when test credentials are supplied.
- Follow-up fixes: restore the main window after saving edited settings, reload dependent Discord lists, guard permission responses against changed selections, preserve saved selections and start-on-boot, open the invite automatically, and refresh the boot toggle. `cargo check --all-targets` and `cargo test` passed (127 tests). Credentialed live setup remains unverified.
- Residual review findings outside this fix: Discord permission overwrite calculation and Windows hidden-file attributes need focused investigation and tests.
- Landed on `dev` in `e9a0a76` and `18ee77b`.
- **Live run on 2026-12-18:** with the test credentials from `.env`, `tests/setup_contract.rs` passed against the test server (category and Proof Forum found, permissions sufficient, invite link carries the application id and `permissions=309237746688`). `setup_rejects_a_wrong_token_as_unauthorized` now covers the wrong token (the test token with a broken signature answers `Unauthorized`); both live setup tests passed, so the last box is ticked.
- **Bug, permission check:** `DiscordProofForum::check_permissions` merges every applicable channel overwrite into one `deny` and one `allow` set, so any allow wins. Discord applies them in order (`@everyone`, then roles together, then the member), so a member overwrite denying a permission that `@everyone` or a role allows is reported as sufficient when it isn't. **Fixed:** the overwrites are now applied in those three layers, each removing its denies before adding its allows. `tests/discord_adapter.rs` covers each layer against Discord-shaped answers.
- **Removed:** the unused `settings::BOT_TOKEN_VARIABLE`, left over from the temporary environment token.
