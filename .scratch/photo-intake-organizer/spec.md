# Spec: Photo Intake Organizer

Status: ready-for-human

## Problem Statement

Delivery Staff copy photos from one or more phones to the office computer, but a single dump can contain several Delivery Dates, Customers, and staff members. The current workflow requires photos to already be arranged as `<Customer>/<YYYY-MM-DD>/`, so a flat dump becomes a collection of Unplaced Photos that staff must sort manually. Filename timestamps and EXIF metadata can disagree or be absent, and exact duplicates can be copied more than once. Customer folder typos can also create duplicate Discord Customer Posts because the current upload ledger identifies uploads by Customer name.

Staff need a safe review workflow that turns a flat dump into confirmed Delivery Folders without guessing a Customer, losing unresolved photos, or re-uploading exact duplicates.

## Solution

Add a Photo Intake Organizer around a configurable Photo Intake Folder. Staff copy phone dumps into that folder; the app recursively scans supported Proof Photos and proposes Photo Review Groups using filename timestamps as the primary capture date/time, EXIF as corroboration, and a configurable rolling inactivity gap. Staff can split, merge, and reassign groups, assign a Customer and one Responsible Staff member, review warnings, and confirm the Organization Session.

Only confirmed photos move into the existing `<Customer>/<YYYY-MM-DD>/` Proof Folder structure. Exact duplicates move to a configurable Duplicates folder. Photos that staff cannot place move to a configurable Photo Holding Folder and can be reviewed later from a separate menu. No source photo is deleted automatically.

Once a Customer Post exists, its Discord Post ID is the stable Customer identity. The Customer folder contains an app-owned `.metadata` file containing the Post ID, last known folder name, marker version, and an integrity value. Folder renames for linked Customers produce persistent in-app notices and tray/OS notifications; changing the Discord title requires explicit confirmation. Existing uploads are migrated from stored Discord Customer Post metadata, with ambiguous cases requiring staff resolution.

## User Stories

1. As Delivery Staff, I want to configure a Photo Intake Folder, so that I can copy phone dumps into a known location without changing the existing Proof Folder.
2. As Delivery Staff, I want to copy photos from multiple phones into one Photo Intake Folder, so that I can process a shared office dump in one Organization Session.
3. As Delivery Staff, I want the app to scan the Photo Intake Folder recursively, so that phone transfer tools that create subfolders do not leave photos unseen.
4. As Delivery Staff, I want the app to ignore its Duplicates, Photo Holding Folder, and review-output folders during an active scan, so that already handled photos are not reprocessed.
5. As Delivery Staff, I want the app to recognize JPEG, PNG, HEIC, and HEIF Proof Photos case-insensitively, so that phone exports are accepted regardless of extension casing.
6. As Delivery Staff, I want the app to ignore videos, documents, hidden operating-system files, and thumbnail files, so that only Proof Photos enter the workflow.
7. As Delivery Staff, I want the app to parse a leading or embedded `YYYYMMDD_HHMMSS` filename timestamp, so that common phone-export names produce a candidate capture time.
8. As Delivery Staff, I want the app to use EXIF capture metadata as corroboration, so that it can identify filename errors.
9. As Delivery Staff, I want the filename timestamp to remain primary when filename and EXIF timestamps differ, so that the established filename convention drives grouping.
10. As Delivery Staff, I want meaningful filename/EXIF disagreement shown as a warning, so that I can confirm the candidate date before organizing a group.
11. As Delivery Staff, I want EXIF time used when a filename supplies a date but no time, so that photos can still be grouped more accurately.
12. As Delivery Staff, I want date-only photos without capture time placed into one date group with a warning, so that the app does not invent a time-based split.
13. As Delivery Staff, I want photos without a supported filename date to fall back to valid EXIF date/time, so that metadata can rescue otherwise unrecognized names.
14. As Delivery Staff, I want photos without a usable date sent to review, so that the app never guesses a Delivery Date.
15. As Delivery Staff, I want the app to propose Photo Review Groups by date and capture-time order, so that a flat dump becomes manageable.
16. As Delivery Staff, I want a configurable rolling inactivity gap, so that group boundaries match the time between separate Customer stops.
17. As Delivery Staff, I want each newly ordered photo to reset the rolling-gap clock, so that the threshold is measured from the immediately preceding photo rather than the oldest photo in the group.
18. As Delivery Staff, I want the rolling-gap setting to default to 30 minutes, so that the first organization session has a safe starting point.
19. As Delivery Staff, I want to split a suggested Photo Review Group, so that photos from multiple Customers in one time window can be separated.
20. As Delivery Staff, I want to merge adjacent Photo Review Groups, so that an overly aggressive time gap can be corrected.
21. As Delivery Staff, I want to move an individual photo between groups, so that unusual capture times do not force an incorrect assignment.
22. As Delivery Staff, I want GPS/location data shown as supporting evidence when present, so that I can spot a likely Customer boundary without relying on unverified automatic location grouping.
23. As Delivery Staff, I want GPS data not to split or assign groups automatically, so that inaccurate or missing phone location data cannot misfile proof.
24. As Delivery Staff, I want to select an existing Customer from known Customer names, so that folder names match existing Discord Customer Posts.
25. As Delivery Staff, I want an explicit Create Customer action for a genuinely new Customer, so that a typo is not silently treated as a new archive.
26. As Delivery Staff, I want warnings when a proposed Customer name resembles an existing Customer by case or spacing, so that I can resolve likely duplicates before upload.
27. As Delivery Staff, I want to choose one Responsible Staff member for an Organization Session, so that a single staff member can claim a whole phone dump efficiently.
28. As Delivery Staff, I want to override the session Responsible Staff member for an individual Delivery, so that exceptional cases remain correct.
29. As Delivery Staff, I want a Photo Review Group to require both a Customer and Delivery Date before finalization, so that no unowned photos enter the Proof Folder.
30. As Delivery Staff, I want multiple confirmed groups for the same Customer and Delivery Date merged into one Delivery Folder, so that the domain's one-Delivery-per-Customer/date rule is preserved.
31. As Delivery Staff, I want original filenames and file bytes preserved when accepted photos move, so that local traceability is retained.
32. As Delivery Staff, I want a final review before any files move, so that I can inspect groups, dates, Customers, staff, conflicts, duplicates, and held photos in one place.
33. As Delivery Staff, I want only explicitly confirmed photos moved into Delivery Folders, so that an incomplete review cannot upload guessed assignments.
34. As Delivery Staff, I want a failed file move reported while the affected photo remains retryable, so that a filesystem error cannot silently lose a photo.
35. As Delivery Staff, I want to cancel an Organization Session without moving unconfirmed photos, so that I can resume after correcting the review.
36. As Delivery Staff, I want exact byte duplicates detected before Customer assignment, so that I do not review the same photo twice.
37. As Delivery Staff, I want the first deterministic copy retained and later exact duplicates moved to a configurable Duplicates folder, so that duplicates are preserved without cluttering the active intake.
38. As Delivery Staff, I want each duplicate record to identify the retained photo, so that I can understand why the duplicate was quarantined.
39. As Delivery Staff, I want unresolved photos moved to a configurable Photo Holding Folder, so that the active Photo Intake Folder is clean for the next session.
40. As Delivery Staff, I want each held photo to retain a reason such as missing date, filename/EXIF conflict, unknown Customer, or manual hold, so that later review is actionable.
41. As Delivery Staff, I want a separate Review Held Photos menu, so that held photos do not appear in the normal new-dump organization screen.
42. As Delivery Staff, I want to select held photos for a new Organization Session, so that I can retry them deliberately without manually moving files back.
43. As Delivery Staff, I want held photos to remain in the holding folder until a later session confirms them, so that a canceled review remains recoverable.
44. As Delivery Staff, I want the app to create a Customer identity marker only after a Discord Customer Post exists, so that provisional folders do not claim an archive identity.
45. As Delivery Staff, I want the Customer folder's `.metadata` file to contain the Discord Customer Post ID, last known folder name, marker version, and integrity value, so that the folder remains linked when renamed.
46. As Delivery Staff, I want a warning if `.metadata` is deleted or altered, so that I do not accidentally break a Customer identity link.
47. As Delivery Staff, I want an action to restore a missing or accidentally corrupted `.metadata` file from the stored Customer identity, so that a harmless mistake is recoverable.
48. As Delivery Staff, I want duplicate Customer Post IDs in two folders reported as an identity conflict, so that one Discord archive cannot silently receive photos from two local Customer identities.
49. As Delivery Staff, I want an already-linked Customer folder rename detected, so that the app can keep the local folder and Discord title aligned.
50. As Delivery Staff, I want the rename notice to show old and new names and offer Update Discord Customer Post or Keep Discord Name, so that Discord changes are deliberate.
51. As Delivery Staff, I want rename notices shown persistently in the app and through tray/OS notifications, so that I do not miss a Customer identity problem.
52. As Delivery Staff, I want a modal dialog only when persistent in-app and tray/OS notifications are unavailable, so that notifications do not unnecessarily interrupt work.
53. As Delivery Staff, I want a newly created or never-uploaded Customer folder not to trigger a rename notice, so that only known historical links are treated as renames.
54. As Delivery Staff, I want existing uploaded folders without `.metadata` backfilled from exact Discord Post metadata in the database, so that current users do not need to re-upload their archive.
55. As Delivery Staff, I want ambiguous historical folder matches to require confirmation, so that migration never guesses the wrong Customer identity.
56. As Delivery Staff, I want exact file hashes retained in the upload ledger, so that moving or renaming a local file does not re-upload it.
57. As Delivery Staff, I want duplicate detection to use stable Customer identity, Delivery Date, and SHA-256, so that a path change does not change upload identity while a different Customer/date remains distinct.
58. As Delivery Staff, I want all notices and review state to survive closing the window, so that unresolved work is not lost.
59. As Delivery Staff, I want the tray status to indicate that organization or Customer identity needs attention, so that I can find pending review without opening every screen.

## Implementation Decisions

- Add a Photo Organizer application service as the single public seam for scanning intake photos, deriving metadata, proposing groups, applying split/merge/move edits, building the review model, confirming sessions, moving files, and producing notices.
- Keep GPUI views thin: they render the review model, send user actions to the organizer service, and display returned notices. They do not parse filenames, read EXIF, decide group boundaries, or move files themselves.
- Use temporary filesystem directories for Photo Intake, review output, Duplicates, Photo Holding, and the existing Proof Folder. The active Proof Folder remains strictly `<Customer>/<YYYY-MM-DD>/`; temporary group labels never enter it.
- Scan intake recursively while excluding the app-managed Duplicates, Photo Holding, and review-output directories.
- Parse supported filename timestamps as the primary capture timestamp. Use EXIF date/time when the filename lacks a usable value or as corroboration when both exist. A date without time has no invented time component.
- Use a configurable 30-minute default rolling inactivity gap. Sort photos by candidate timestamp and compare each photo to the immediately preceding photo; a gap greater than the configured value starts a new suggested Photo Review Group.
- Treat filename/EXIF date disagreement as a visible review warning. Filename-derived dates remain primary unless staff overrides them during review.
- Treat GPS as evidence-only in this feature. Do not use GPS to split or assign groups automatically.
- Require Customer and Delivery Date confirmation before moving a photo into a Delivery Folder. Multiple confirmed groups for the same Customer/date merge into one final Delivery Folder.
- Preserve original filenames and bytes when moving accepted files. Do not delete source photos automatically.
- Move exact byte duplicates to a configurable Duplicates folder and unresolved photos to a configurable Photo Holding Folder, preserving a reason for every held photo. Review Held Photos is a separate menu that can start a later Organization Session from the holding folder.
- Apply one Organization Session Responsible Staff member by default, with per-Delivery override.
- Extend the existing ProofForum port for Customer Post resolution and explicit Customer Post title rename. Use the existing fake forum for integration tests; no live Discord dependency is needed for the organizer tests.
- Use Discord Customer Post ID as the stable Customer identity after the first successful Customer Post exists. Before that point, a Customer folder is provisional and identified only by its name.
- Store a visible app-owned `.metadata` marker next to Customer date folders. The marker includes version, Discord Customer Post ID, last known folder name, and an integrity value intended to detect accidental edits, deletion, or casual tampering.
- Store the corresponding stable Customer identity and marker state in SQLite. Migrate existing name-based upload records using exact Discord Customer Post metadata. Backfill markers only for unambiguous matches; surface renamed or ambiguous historical folders for staff resolution.
- Keep uploaded-photo identity as stable Customer identity + Delivery Date + SHA-256 content hash. Local absolute path and filename are not identity fields.
- Produce persistent in-app notices for unresolved groups, marker problems, Customer-name similarity, and linked-folder renames. Also send tray/OS notifications where available, with a modal fallback only when those channels are unavailable.
- Add configuration for the Photo Intake Folder, rolling inactivity gap, Duplicates folder, and Photo Holding Folder through the existing settings/configuration seam.

## Testing Decisions

- Test observable behavior at the Photo Organizer application-service seam using temporary directories, deterministic metadata fixtures, a fake clock/configuration, a fake ProofForum, and the real SQLite ledger.
- Cover recursive scanning, ignored directories/files, supported extensions, filename timestamp parsing, EXIF fallback/corroboration, date-only photos, missing dates, rolling inactivity grouping, configurable thresholds, and GPS evidence presentation.
- Cover manual split, merge, and photo reassignment; Customer and Responsible Staff assignment; same Customer/date merging; final confirmation; cancellation; and failed moves.
- Cover duplicate quarantine, unresolved holding with reasons, later Review Held Photos sessions, and preservation of filenames/bytes.
- Cover marker creation, validation, missing-marker restoration, altered-marker warnings, duplicate Post ID conflicts, linked-folder rename detection, explicit Discord title actions, and no notification for never-uploaded folders.
- Cover historical ledger migration and marker backfill for exact, missing, ambiguous, and renamed Customer Post matches.
- Extend existing `upload_engine` integration-style tests for stable identity and duplicate behavior, existing `proof_folder` tests for filesystem classification, existing fake forum contract tests for Customer Post operations, and focused UI tests for review rendering and notices.
- Test external behavior and domain invariants, not private parsing helpers, marker serialization details, widget implementation, or source text.
- Do not require live Discord credentials for organizer tests. Existing live Proof Forum tests remain responsible for validating the real adapter contract.

## Out of Scope

- Direct phone connectivity, phone-side import, or automatic photo transfer from a staff phone.
- Automatic Customer assignment from GPS, image contents, OCR, filename address text, or other heuristics.
- Automatic GPS-based grouping; location remains evidence-only until a later decision establishes accurate behavior.
- Automatic parsing of every possible staff filename convention. The first version supports the demonstrated `YYYYMMDD_HHMMSS` timestamp shape and sends other names to review or EXIF fallback.
- Changing the existing Discord archive model: Discord remains upload-only for Proof Photos, and the app never downloads photos or deletes Discord content.
- Freeing local disk space or verifying/deleting local originals after Discord upload.
- Automatic background watching of the Photo Intake Folder; this feature provides an explicit Organization Session. Automatic upload scheduling remains a separate concern.
- Replacing the existing Delivery table, gallery, or Responsible Staff editing workflow beyond the organizer's session default and handoff of confirmed values.
- Malicious tamper resistance for a person who can alter both the marker and the app database. Marker integrity is intended for accidental edits, deletion, copying mistakes, and casual curiosity.

## Further Notes

- The current upload ledger uses Customer name + Delivery Date + SHA-256. The migration to stable Discord-backed Customer identity is a schema and behavior change that must preserve existing uploaded records without causing re-uploads.
- The existing Proof Folder scanner treats root-level photos as Unplaced Photos. The Photo Intake Folder deliberately separates flat-dump organization from normal upload scanning.
- A Customer folder rename notification applies only when the folder is already linked to a Discord Customer Post through stored identity. New or never-uploaded folders do not produce rename notifications.
- The 30-minute threshold is a starting default, not a permanent business rule; configuration and manual group editing are required because real staff routes may vary.
