# 07: Automatic uploads and status

**What to build:** Staff no longer need to click anything: new Pending Photos are uploaded soon after they appear, once they've finished copying. The window shows upload progress, and the tray tooltip says whether the app is idle, uploading, or has a problem. "Upload now" still forces a pass immediately.

**Blocked by:** 01, 03

**Status:** ready-for-agent

- [ ] A filesystem watcher on the Proof Folder schedules an upload pass when photos are added or moved, and a periodic rescan does the same as a safety net
- [ ] A photo is uploaded only once settled: its size and modification time haven't changed for a short quiet period, so a half-copied file is never uploaded
- [ ] Only one upload pass runs at a time; triggers during a pass queue a single follow-up pass
- [ ] The window shows progress during a pass (photos done of total, current Customer and Delivery Date)
- [ ] The tray tooltip shows idle, uploading or problem, and updates as the state changes
- [ ] Engine tests cover settle detection and single-pass behaviour with a controllable clock
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
