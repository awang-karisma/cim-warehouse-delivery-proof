# 07: Customer rename and identity-conflict workflow

**What to build:** Linked Customer folder renames and marker problems become actionable notices. Staff can explicitly update the Discord Customer Post title or keep the Discord name, restore an accidentally deleted marker, and resolve duplicate or conflicting Customer identities.

**Blocked by:** 01: Stable Customer identity and marker migration; 04: Review and confirm an Organization Session.

**Status:** ready-for-human

- [x] A rename is detected only for a Customer folder already linked to an uploaded Discord Customer Post.
- [x] New or never-uploaded Customer folders do not produce rename notices.
- [ ] The notice shows the old and new folder names and offers Update Discord Customer Post or Keep Discord Name.
- [x] The marker's stored folder name changes only after the staff decision is resolved.
- [x] Updating the Discord Customer Post title keeps it mirrored to the current local folder name.
- [ ] Keeping the Discord name leaves the mismatch visible for later handling.
- [ ] Missing or altered markers offer restoration from the stored identity.
- [x] Two folders with the same Discord Post ID produce an identity conflict and do not silently upload.
- [ ] Customer-name similarity warnings require explicit link-existing or create-new handling.
- [ ] Notices persist in-app and produce tray/OS notifications when available.

## Comments

- `UploadEngine::scan_identity_attention` checks identity and name warnings without hashing photos or writing to Discord. The shell runs it during hidden startup and background refresh, combines it with organizer attention in the tray, and retains existing warnings when lookup fails. Core rename and conflict operations are covered through the fake Proof Forum and ledger.
- After the UI redesign, verify the old/new name notice, both rename choices, the retained mismatch, marker restoration, and explicit similar-name decisions. Verify tray attention from hidden startup and actual OS notification delivery. The live Proof Forum and setup contracts passed; they do not verify the desktop workflow. UI tests are deferred until the redesign.
