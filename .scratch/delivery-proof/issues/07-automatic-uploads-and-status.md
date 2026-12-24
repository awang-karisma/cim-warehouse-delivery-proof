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

## Comments

- Not started. What's there now: the tray tooltip already shows a problem state (ticket 08, `tray-tooltip-problem`) but not idle or uploading. The 5-minute timer in `src/shell/mod.rs` only refreshes attention (`refresh_attention`) and never runs an upload pass. `UploadNowView` emits `UploadPassFinished`, which both the Deliveries table and the Supplier Receipts workspace listen to; automatic passes should emit it too, for the Supplier engine as well as the Customer one.
