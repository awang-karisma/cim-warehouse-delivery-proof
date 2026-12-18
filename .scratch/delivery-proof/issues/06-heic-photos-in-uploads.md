# 06: HEIC photos in uploads

**What to build:** HEIC/HEIF Pending Photos are converted to JPEG, the right way up, before upload, so they preview inline in Discord. The local original is never modified or replaced, and conversion runs off the UI thread.

**Blocked by:** 02, 03

**Status:** ready-for-human

- [x] HEIC and HEIF photos (any case of extension) are converted to quality-85 JPEG in a temp or cache location and uploaded in place of the original
- [x] EXIF orientation is applied before encoding, so a rotated sample arrives upright
- [x] The original HEIC is untouched, and the upload ledger records the original's content hash, so a restart doesn't convert and upload it again
- [x] A HEIC that fails to decode is reported as a per-photo error (a message key) and doesn't stop the rest of the pass
- [x] Engine tests with a sample HEIC fixture, and one with a non-default orientation, check that the fake received a JPEG with the expected dimensions and orientation
- [x] Conversion runs on a background thread, and the window stays responsive during a pass
- [ ] Manual: a photo taken directly on a staff Samsung phone converts with the correct orientation, and is added as a test fixture if allowed

## Comments

Landed on `dev` in `d258ce4`. Only the Samsung phone check below is left, for a human with a staff phone.

- **Module move:** `src/heic.rs` moved from the binary into the library crate (`warehouse_delivery_proof::heic`), so the engine and `--heic-only` share it. `src/heic_only.rs` now imports it from the library; `tests/heic_only.rs` passes unchanged.
- **Photo preparation:** `src/photo_preparation.rs` turns a Pending Photo into its attachment. JPEG and PNG go up unchanged. HEIC/HEIF (`heic::is_heic_file_name`, any case) goes through `heic::convert_to_jpeg` into `<OS temp>/warehouse-delivery-proof-<pid>-<n>.jpg`, is read back, and is deleted afterwards. It is uploaded as `<name>.jpg`. The scanner (`proof_folder::is_photo`) now counts `.heic`/`.heif` as Proof Photos.
- **Orientation deviates slightly from the wording "EXIF orientation is applied":** libheif already applies the HEIF `irot`/`imir` properties, which is where phones record orientation. The HEIF spec says to ignore EXIF Orientation when those are present, and iPhones still leave EXIF Orientation set (for example 6), so applying both rotates twice. `heic::decode` therefore applies EXIF Orientation only when the file has no `irot`/`imir` property. It checks with a small ISO-BMFF walk of `meta/iprp/ipco`, because the pinned `v1_17` libheif API has no transformation-property query. This walk counts properties of any item, not only the primary image's. Three fixtures cover the cases: `irot` only, EXIF 6 only, and `irot` plus a stale EXIF 6. Each must arrive 48×64 with the red corner top-right, and the converted JPEG carries no EXIF orientation. Mutating the guard either way fails the test. `--heic-only` output is now upright too.
- **Per-photo errors:** a HEIC that fails to decode or convert adds `upload-error-photo-unconvertible` (`path`, `detail`) to the new `UploadPassReport::photo_errors`, stays Pending, and the pass goes on. A Delivery whose only photos fail gets no Customer Post (the post is now found or created lazily, per batch). With failures, `UploadPassReport::notice()` returns `upload-result-with-failures` (`photos`, `deliveries`, `failed`), and the "Upload now" view lists each photo's error under the result line. An unreadable original still stops the pass with `upload-error-photo-unreadable`, as before.
- **Ledger:** the content hash stays the original file's, so restarts and duplicate copies don't convert or upload again (engine test).
- **Fixtures:** `tests/fixtures/make-heic-fixtures.sh` regenerates the four 64×48 fixtures locally with ImageMagick, exiv2, heif-enc and a small python3 patch of the EXIF Orientation tag. heif-enc itself turns EXIF orientation into `irot` and resets the tag.
- **Background thread / responsiveness, checked live on 2026-12-18 (Linux, debug build):** the engine converts on the calling thread, and the view already runs the pass on GPUI's background executor. Setup: temporary `XDG_CONFIG_HOME`/`XDG_DATA_HOME`, the test bot and test server, and a `bk-test-…-heic Puskesmas Ubung` Customer. Driven through the GPUI Kit driver, "Upload now" uploaded 4000×3000 HEICs (one rotated), a rotated small HEIF and a JPEG, and skipped a broken HEIC. Discord reports the attachments as `image/jpeg`, 4000×3000 and 3000×4000 for the rotated one. The ledger holds the originals' hashes and no temp JPEGs were left behind. During a second ~5 s pass, 33 clicks in the window were each answered within 77 ms.
- **Pending, manual:** a photo taken directly on a staff Samsung phone has not been tried. Convert it (e.g. `--heic-only`, or an upload pass) and check that it comes out upright. If allowed, add it to `tests/fixtures/` with an engine test. If Samsung writes EXIF orientation without `irot`, the EXIF fallback covers it.
- **Not handled (follow-ups):** the converted JPEG carries no metadata. EXIF (date taken, GPS) and any ICC colour profile are dropped, so Display-P3 photos may look slightly less saturated. Oversized photos aren't downscaled yet. Size-based batching and the per-file limit are separate tickets.

