# Photo intake uses review groups and Discord-backed Customer identity

Staff copy phone photos into a configurable Photo Intake Folder. The app organizes the flat dump into temporary Photo Review Groups using the filename timestamp as the primary date/time, EXIF as corroboration, and a configurable rolling inactivity gap. Staff can split, merge, and reassign groups before confirming an Organization Session.

No photo enters a Delivery Folder until its Customer and Delivery Date are confirmed. Accepted photos keep their original filenames and move to the existing `<Customer>/<YYYY-MM-DD>/` layout. Exact duplicates move to a separate Duplicates folder. Photos that remain unresolved move to a configurable Photo Holding Folder and can be reviewed from a separate menu in a later Organization Session. The app never deletes these source photos automatically.

A Customer folder has no stable identity before its first successful Discord upload. Once a Customer Post exists, its Discord Post ID is the stable Customer identity. The Customer folder contains an app-owned `.metadata` file with the Post ID, last known folder name, marker version, and an integrity value. A folder rename for an already-linked Customer produces a persistent in-app notice and tray/OS notification; changing the Discord title requires explicit staff confirmation. Missing or altered metadata produces a warning and offers restoration or explicit relinking rather than guessing.

Existing upload records are migrated using Discord Customer Post metadata. Exact, unambiguous matches may be backfilled automatically; renamed or ambiguous folders require staff resolution. Uploaded-photo identity is Customer identity, Delivery Date, and exact file content hash, so local path and filename changes do not cause re-uploads.

GPS data is evidence only for the initial workflow. Automatic location-based grouping remains a future decision until photo location accuracy is established.

## Consequences

- Phone transfers can contain multiple Customers, dates, and Delivery Staff without requiring a phone connection.
- Staff review is required where filenames, EXIF, Customer assignment, or identity markers are uncertain.
- The active intake folder stays clean after a session, while unresolved and duplicate photos remain recoverable.
- Customer folder renames can remain linked to the same Discord archive without relying on mutable names.
- The upload ledger needs a migration from name-based Customer references to stable Discord-backed Customer identity.
