-- The upload ledger: what has been uploaded to the Proof Forum.
-- A photo is Pending when its (customer, delivery_date, content_hash) has no row.

CREATE TABLE customer_posts (
    customer TEXT PRIMARY KEY NOT NULL,
    post_id TEXT NOT NULL
) STRICT;

CREATE TABLE uploaded_photos (
    id INTEGER PRIMARY KEY,
    customer TEXT NOT NULL,
    -- YYYY-MM-DD
    delivery_date TEXT NOT NULL,
    -- SHA-256 of the original file, lowercase hex.
    content_hash TEXT NOT NULL,
    message_id TEXT NOT NULL,
    attachment_id TEXT NOT NULL,
    local_path TEXT NOT NULL,
    uploaded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE INDEX uploaded_photos_by_delivery
    ON uploaded_photos (customer, delivery_date, content_hash);
