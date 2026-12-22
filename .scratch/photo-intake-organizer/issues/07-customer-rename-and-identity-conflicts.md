# 07: Customer rename and identity-conflict workflow

**What to build:** Linked Customer folder renames and marker problems become actionable notices. Staff can explicitly update the Discord Customer Post title or keep the Discord name, restore an accidentally deleted marker, and resolve duplicate or conflicting Customer identities.

**Blocked by:** 01: Stable Customer identity and marker migration; 04: Review and confirm an Organization Session.

**Status:** ready-for-agent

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

- Identity attention is not yet surfaced when the app starts hidden; this remains implementation work, not solely a human check. Core rename and conflict operations are covered through the fake ProofForum and ledger.
- UI tests are deferred until the user-requested UI redesign. Afterward, verify the notice choices, retained mismatch, marker restoration and similarity decisions on the desktop; check notifications and a Discord title update with live credentials.
