-- A Customer folder renamed outside the app kept its Deliveries' Responsible
-- Staff and Courier under the old folder name. Move them to the name the
-- folder's Customer Post is linked by now; a name already set under the new
-- name for the same date is kept.
CREATE TEMP TABLE renamed_customers AS
SELECT p.customer AS old_name, l.folder_name AS new_name
FROM customer_posts p
JOIN customer_links l ON l.post_id = p.post_id
WHERE l.folder_name <> p.customer
  -- A folder that took the old name since is a Customer of its own.
  AND p.customer NOT IN (SELECT folder_name FROM customer_links);

UPDATE OR IGNORE delivery_staff
SET customer = (SELECT new_name FROM renamed_customers WHERE old_name = delivery_staff.customer)
WHERE customer IN (SELECT old_name FROM renamed_customers);
DELETE FROM delivery_staff WHERE customer IN (SELECT old_name FROM renamed_customers);

UPDATE OR IGNORE delivery_couriers
SET customer = (SELECT new_name FROM renamed_customers WHERE old_name = delivery_couriers.customer)
WHERE customer IN (SELECT old_name FROM renamed_customers);
DELETE FROM delivery_couriers WHERE customer IN (SELECT old_name FROM renamed_customers);

DROP TABLE renamed_customers;
