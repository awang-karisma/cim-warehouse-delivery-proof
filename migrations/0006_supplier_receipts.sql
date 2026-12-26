-- Supplier receipt uploads use an independent namespace and post mapping.
-- Existing rows remain in the Customer namespace.

ALTER TABLE uploaded_photos ADD COLUMN namespace TEXT NOT NULL DEFAULT 'customer';

CREATE INDEX uploaded_photos_by_namespace_delivery
    ON uploaded_photos (namespace, customer, delivery_date, content_hash);

CREATE TABLE supplier_posts (
    supplier TEXT PRIMARY KEY NOT NULL,
    post_id TEXT NOT NULL
) STRICT;
