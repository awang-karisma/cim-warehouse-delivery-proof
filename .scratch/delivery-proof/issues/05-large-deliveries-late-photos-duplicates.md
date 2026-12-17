# 05: Large Deliveries, late photos and duplicates

**What to build:** A Delivery with more Proof Photos than one Discord message can hold is uploaded completely, across several messages with the same label. Photos over Discord's per-file size limit are shrunk until they fit, without changing the local original. Photos added to an already-uploaded Delivery Folder go up as a new message with the same Delivery Date label. The same photo copied in twice, or renamed, is uploaded only once per Delivery.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Pending Photos are grouped into messages that respect Discord's attachments-per-message and total-size limits, read from Discord where possible; every message carries the Delivery's label
- [ ] An oversized photo is downscaled and re-encoded to JPEG until it fits; the original file is byte-for-byte unchanged
- [ ] A late photo in an already-uploaded Delivery goes up as a new message with the same label; the photos already uploaded are not uploaded again
- [ ] Two files with identical content in one Delivery Folder upload once; renaming an uploaded photo doesn't re-upload it
- [ ] Engine tests against the fake cover all four behaviours
