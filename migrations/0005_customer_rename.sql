ALTER TABLE customer_links ADD COLUMN kept_discord_name TEXT;
ALTER TABLE customer_links ADD COLUMN marker_folder_name TEXT;
CREATE TABLE approved_new_customers (
    customer TEXT NOT NULL,
    existing_title TEXT NOT NULL,
    PRIMARY KEY (customer, existing_title)
);
