# 05: Large Deliveries, late photos and duplicates

**What to build:** A Delivery with more Proof Photos than one Discord message can hold is uploaded completely, across several messages with the same label. Photos over Discord's per-file size limit are shrunk until they fit, without changing the local original. Photos added to an already-uploaded Delivery Folder go up as a new message with the same Delivery Date label. The same photo copied in twice, or renamed, is uploaded only once per Delivery.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Pending Photos are grouped into messages that respect Discord's attachments-per-message and total-size limits, read from Discord where possible; every message carries the Delivery's label
- [ ] An oversized photo is downscaled and re-encoded to JPEG until it fits; the original file is byte-for-byte unchanged
- [x] A late photo in an already-uploaded Delivery goes up as a new message with the same label; the photos already uploaded are not uploaded again
- [x] Two files with identical content in one Delivery Folder upload once; renaming an uploaded photo doesn't re-upload it
- [ ] Engine tests against the fake cover all four behaviours

## Comments

- Already in place from earlier tickets: `UploadEngine::upload_pass` splits Pending Photos by count only (`MAX_PHOTOS_PER_MESSAGE = 10`, hard-coded in `src/upload_engine.rs`), with the Indonesian date label on each message. The ledger keys uploads on content hash per Customer and Delivery Date, so copies and renames upload once. Covered in `tests/upload_engine.rs` by `late_photos_go_up_as_a_new_message_with_the_same_label`, `copies_of_one_photo_in_a_delivery_upload_once` and `a_large_delivery_failing_after_its_first_message_keeps_the_rest_pending`; there's no dedicated test for a rename.
- **Left:** splitting by total size and reading the limits from Discord where possible; downscaling oversized photos (none of that exists yet); a rename test and a size-split test against the fake.
