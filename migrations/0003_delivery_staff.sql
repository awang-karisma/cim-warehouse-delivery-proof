CREATE TABLE delivery_staff (
    customer TEXT NOT NULL,
    delivery_date TEXT NOT NULL,
    staff TEXT NOT NULL,
    PRIMARY KEY (customer, delivery_date)
) STRICT;

CREATE TABLE organization_drafts (
    intake_folder TEXT NOT NULL,
    proof_folder TEXT NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY (intake_folder, proof_folder)
) STRICT;
