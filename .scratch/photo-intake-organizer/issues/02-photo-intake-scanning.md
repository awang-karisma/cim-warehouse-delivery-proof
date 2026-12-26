# 02: Photo Intake Folder configuration and safe scanning

**What to build:** Staff can configure a separate Photo Intake Folder, Duplicates folder, and Photo Holding Folder. The app recursively scans the intake folder for supported Proof Photos while ignoring managed output folders, hidden files, operating-system thumbnails, videos, and documents.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] Settings expose configurable Photo Intake, Duplicates, and Photo Holding folders.
- [x] The organizer scans the Photo Intake Folder recursively.
- [x] JPEG, PNG, HEIC, and HEIF extensions are recognized case-insensitively.
- [x] Duplicates, Photo Holding, and review-output directories are excluded from active intake scans.
- [x] Hidden files, videos, documents, `Thumbs.db`, `.DS_Store`, and `desktop.ini` are ignored.
- [x] The UI can show the scanned intake photos through the organizer review surface.
