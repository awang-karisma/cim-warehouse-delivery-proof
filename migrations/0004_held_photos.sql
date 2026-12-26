CREATE TABLE held_photos (
    source_path TEXT NOT NULL,
    holding_path TEXT NOT NULL PRIMARY KEY,
    reason TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    moved INTEGER NOT NULL DEFAULT 0 CHECK (moved IN (0, 1))
) STRICT;
