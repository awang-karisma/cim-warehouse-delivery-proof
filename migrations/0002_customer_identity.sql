-- Keep every historical row, including those without an unambiguous post.
ALTER TABLE uploaded_photos ADD COLUMN post_id TEXT;
UPDATE uploaded_photos SET post_id = (
    SELECT p.post_id FROM customer_posts p
    WHERE p.customer = uploaded_photos.customer
      AND (SELECT count(*) FROM customer_posts WHERE post_id = p.post_id) = 1
);
CREATE INDEX uploaded_photos_by_post ON uploaded_photos (post_id, delivery_date, content_hash);
CREATE TABLE customer_links (
    post_id TEXT PRIMARY KEY NOT NULL,
    folder_name TEXT NOT NULL UNIQUE,
    marker_written INTEGER NOT NULL DEFAULT 0,
    missing_acknowledged INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO customer_links (post_id, folder_name)
SELECT p.post_id, p.customer FROM customer_posts p
WHERE (SELECT count(*) FROM customer_posts WHERE post_id = p.post_id) = 1;
CREATE TABLE dismissed_customer_history (
    customer TEXT PRIMARY KEY NOT NULL
) STRICT;
