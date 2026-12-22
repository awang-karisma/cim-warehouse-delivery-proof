# 03: Timestamp-based Photo Review Groups

**What to build:** The organizer turns scanned intake photos into suggested Photo Review Groups using filename timestamps as the primary source, EXIF as corroboration or fallback, and a configurable rolling inactivity gap. Staff can see missing-date and metadata-conflict warnings, with GPS displayed only as evidence.

**Blocked by:** 02: Photo Intake Folder configuration and safe scanning.

**Status:** done

- [x] Supported `YYYYMMDD_HHMMSS` timestamps are parsed from demonstrated filename shapes.
- [x] Filename timestamps are primary; EXIF date/time is used as corroboration or fallback when filename metadata is unusable.
- [x] Filename/EXIF disagreements are visible warnings and never silently discarded.
- [x] Photos with no usable date are placed in review with a missing-date reason.
- [x] A configurable rolling inactivity gap defaults to 30 minutes and compares each photo with the immediately preceding photo.
- [x] Date-only photos without capture time remain in one date group with a warning.
- [x] GPS data, when present, is shown as evidence and never automatically assigns or splits a group.
- [x] The organizer UI renders suggested groups and their warnings.
