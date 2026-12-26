# 01: Stable Customer identity and marker migration

**What to build:** Existing uploaded Customer folders become linked to their Discord Customer Posts, and new linked Customer folders carry a visible `.metadata` marker. The upload ledger uses stable Discord-backed Customer identity so folder renames and local path changes do not create duplicate archive identities.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] Existing upload records can be associated with a Discord Customer Post ID from stored post metadata without re-uploading photos.
- [x] A linked Customer folder has an app-owned `.metadata` marker containing the marker version, Discord Customer Post ID, last known folder name, and an accidental-edit integrity value.
- [x] Missing or altered markers produce a persistent warning and offer restoration from the stored Customer identity.
- [x] Exact historical matches can be backfilled automatically; ambiguous, missing, or renamed matches require staff resolution.
- [x] The upload ledger can identify an uploaded photo by stable Customer identity, Delivery Date, and SHA-256 content hash.
- [x] Existing upload-engine behavior remains green and does not re-upload migrated records.
