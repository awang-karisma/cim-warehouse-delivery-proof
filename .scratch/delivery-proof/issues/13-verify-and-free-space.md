# 13: Verify and free space

**What to build:** Staff can reclaim disk space safely. "Free space" on a Delivery first checks through Discord that every photo's copy still exists. It then deletes only the verified local originals, and removes the Delivery Folder once it's empty. A separate "Verify" action checks every uploaded photo and turns any photo whose Discord copy is missing back into a Pending Photo, so it's uploaded again from the local copy. Nothing in Discord is ever deleted (ADR 0002).

**Blocked by:** 10

**Status:** ready-for-agent

- [ ] "Free space" verifies each photo's message and attachment through the Proof Forum port before deleting its local original; an unverified photo is kept and reported
- [ ] The Delivery Folder is removed only when it's empty; the Customer folder is removed only when it has no Delivery Folders left
- [ ] Freeing space asks for confirmation and states how many photos and how much space will be freed
- [ ] "Verify" turns photos with a missing Discord copy, but a local copy, back into Pending Photos, and the next pass uploads them again
- [ ] Deleting local files or folders outside the app never causes any Discord deletion or edit
- [ ] Engine tests against the fake (including a "lost" message) cover all of the above
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
