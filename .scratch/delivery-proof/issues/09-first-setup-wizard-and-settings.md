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

**Status:** ready-for-agent

- [ ] The wizard opens on first launch, or whenever settings are incomplete, and the upload pass doesn't run until setup is complete
- [ ] The language step comes first and switches the wizard's language immediately
- [ ] The Proof Folder is chosen with the OS folder picker
- [ ] A wrong token is rejected at its step with a clear message
- [ ] The invite step builds the invite link from the bot's application id: scope `bot`, with the production permissions View Channel, Send Messages, Send Messages in Threads, Create Public Threads, Attach Files and Read Message History.
- [ ] The invite step opens the link in the default browser and also shows it to copy.
- [ ] The invite step checks Discord every few seconds and moves on automatically once the bot appears in a server. A "Check again" button is also offered.
- [ ] The invite step explains what to do when the bot is private ("Public Bot" off), since then only its owner can invite it.
- [ ] If the bot is already in at least one server, the invite step is skipped. The server list offers "Invite to another server", which reopens the same link.
- [ ] A permission warning on the chosen Proof Forum offers the invite link again, to grant the missing permissions.
- [ ] The server, category and Proof Forum lists come from Discord through the Proof Forum port
- [ ] Missing permissions (view, create posts, send messages, attach files, read history) are reported before the wizard finishes
- [ ] Start-on-boot registers the app to start with `--start-hidden` on Windows and Linux, and unregisters it when turned off
- [ ] The token is kept in the OS credential store, never in the Proof Folder, the config file or the log
- [ ] The settings screen edits every wizard choice; changing the token or the Proof Forum re-runs the relevant checks
- [ ] The temporary config file and environment token from 03 are removed
- [ ] Live setup test on the test server, skipped without credentials: the prepared category and Proof Forum are found, permissions are reported sufficient, and a wrong token is rejected, and the invite link carries the expected application id and permissions
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
