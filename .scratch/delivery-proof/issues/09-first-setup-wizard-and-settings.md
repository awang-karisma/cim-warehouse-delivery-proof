# 09: First-setup wizard and settings

**What to build:** On first launch, a step-by-step wizard configures the app with no file editing. The steps are:
1. Choose the language.
2. Choose the Proof Folder with the OS folder picker.
3. Paste the bot token, checked immediately.
4. Choose the server, category and Proof Forum from lists fetched from Discord, with a warning if the bot lacks the permissions it needs.
5. Choose whether to start with the computer.

The bot token is stored in the OS credential store. A settings screen lets staff change any of this later. The temporary config file and environment token from ticket 03 are replaced.

**Blocked by:** 01, 03

**Status:** ready-for-agent

- [ ] The wizard opens on first launch, or whenever settings are incomplete, and the upload pass doesn't run until setup is complete
- [ ] The language step comes first and switches the wizard's language immediately
- [ ] The Proof Folder is chosen with the OS folder picker
- [ ] A wrong token is rejected at its step with a clear message
- [ ] The server, category and Proof Forum lists come from Discord through the Proof Forum port
- [ ] Missing permissions (view, create posts, send messages, attach files, read history) are reported before the wizard finishes
- [ ] Start-on-boot registers the app to start with `--start-hidden` on Windows and Linux, and unregisters it when turned off
- [ ] The token is kept in the OS credential store, never in the Proof Folder, the config file or the log
- [ ] The settings screen edits every wizard choice; changing the token or the Proof Forum re-runs the relevant checks
- [ ] The temporary config file and environment token from 03 are removed
- [ ] Live setup test on the test server, skipped without credentials: the prepared category and Proof Forum are found, permissions are reported sufficient, and a wrong token is rejected
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
