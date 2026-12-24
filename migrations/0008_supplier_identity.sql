-- Supplier folders get the identity rules of Customer folders, kept in their
-- own tables so a Supplier and a Customer never share a link, a rename
-- decision or a dismissed history.
CREATE TABLE supplier_links (
    post_id TEXT PRIMARY KEY NOT NULL,
    folder_name TEXT NOT NULL UNIQUE,
    marker_written INTEGER NOT NULL DEFAULT 0,
    missing_acknowledged INTEGER NOT NULL DEFAULT 0,
    kept_discord_name TEXT,
    marker_folder_name TEXT
) STRICT;

CREATE TABLE dismissed_supplier_history (
    supplier TEXT PRIMARY KEY NOT NULL
) STRICT;

-- Supplier uploads recorded without a post get it when exactly one Supplier
-- has that post; others stay unlinked for a staff decision.
UPDATE uploaded_photos SET post_id = (
    SELECT p.post_id FROM supplier_posts p
    WHERE p.supplier = uploaded_photos.customer
      AND (SELECT count(*) FROM supplier_posts WHERE post_id = p.post_id) = 1
)
WHERE namespace = 'supplier' AND post_id IS NULL;

-- Existing Supplier Posts become links without re-uploading; the app writes
-- each folder's marker the next time it sees the folder.
INSERT INTO supplier_links (post_id, folder_name)
SELECT p.post_id, p.supplier FROM supplier_posts p
WHERE (SELECT count(*) FROM supplier_posts WHERE post_id = p.post_id) = 1;
