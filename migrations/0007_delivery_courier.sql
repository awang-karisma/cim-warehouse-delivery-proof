-- The Courier of a Delivery, alongside its Responsible Staff (delivery_staff).
CREATE TABLE delivery_couriers (
    customer TEXT NOT NULL,
    delivery_date TEXT NOT NULL,
    courier TEXT NOT NULL,
    PRIMARY KEY (customer, delivery_date)
) STRICT;

-- The Responsible Staff and Courier a posted message's label shows. A message
-- without a row shows neither: it was labelled with the Delivery Date alone.
CREATE TABLE message_details (
    message_id TEXT PRIMARY KEY NOT NULL,
    staff TEXT,
    courier TEXT
) STRICT;
