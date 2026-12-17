# 06: HEIC photos in uploads

**What to build:** HEIC/HEIF Pending Photos are converted to JPEG, the right way up, before upload, so they preview inline in Discord. The local original is never modified or replaced, and conversion runs off the UI thread.

**Blocked by:** 02, 03

**Status:** ready-for-agent

- [ ] HEIC and HEIF photos (any case of extension) are converted to quality-85 JPEG in a temp or cache location and uploaded in place of the original
- [ ] EXIF orientation is applied before encoding, so a rotated sample arrives upright
- [ ] The original HEIC is untouched, and the upload ledger records the original's content hash, so a restart doesn't convert and upload it again
- [ ] A HEIC that fails to decode is reported as a per-photo error (a message key) and doesn't stop the rest of the pass
- [ ] Engine tests with a sample HEIC fixture, and one with a non-default orientation, check that the fake received a JPEG with the expected dimensions and orientation
- [ ] Conversion runs on a background thread, and the window stays responsive during a pass
- [ ] Manual: a photo taken directly on a staff Samsung phone converts with the correct orientation, and is added as a test fixture if allowed
