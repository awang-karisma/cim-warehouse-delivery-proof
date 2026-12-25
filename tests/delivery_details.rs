//! Responsible Staff and Courier through the upload engine's public
//! interface, against the in-memory Proof Forum fake: what the Delivery's
//! messages in its Customer Post are labelled with, before and after upload.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::civil::date;
use tempfile::TempDir;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::notice::keys;
use warehouse_delivery_proof::proof_forum::ProofForumError;
use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;
use warehouse_delivery_proof::upload_engine::{
    DeliveryDetails, DeliveryKey, KnownNames, UploadEngine,
};

struct World {
    proof_folder: TempDir,
    data_folder: TempDir,
    forum: Arc<FakeProofForum>,
}

impl World {
    fn new() -> Self {
        Self {
            proof_folder: TempDir::new().unwrap(),
            data_folder: TempDir::new().unwrap(),
            forum: Arc::new(FakeProofForum::new()),
        }
    }

    fn ledger_path(&self) -> PathBuf {
        self.data_folder
            .path()
            .join("warehouse-delivery-proof.sqlite3")
    }

    fn engine(&self) -> UploadEngine {
        UploadEngine::new(
            self.proof_folder.path(),
            self.forum.clone(),
            self.ledger_path(),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    fn supplier_engine(&self) -> UploadEngine {
        UploadEngine::new_supplier(
            self.proof_folder.path(),
            self.forum.clone(),
            self.ledger_path(),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    /// `count` distinct photos in `<customer>/<date>/`, named after `prefix`.
    fn photos(&self, customer: &str, day: &str, prefix: &str, count: usize) {
        let folder = self.proof_folder.path().join(customer).join(day);
        fs::create_dir_all(&folder).unwrap();
        for i in 0..count {
            fs::write(
                folder.join(format!("{prefix}_{i:02}.jpg")),
                format!("{customer} {day} {prefix} {i}"),
            )
            .unwrap();
        }
    }

    /// The labels of a Customer Post's photo messages, in posting order.
    fn labels(&self, title: &str) -> Vec<String> {
        let posts = self.forum.customer_posts_titled(title);
        assert_eq!(posts.len(), 1, "Customer Posts titled {title:?}: {posts:?}");
        posts[0]
            .messages
            .iter()
            .skip(1)
            .map(|m| m.label.clone())
            .collect()
    }

    fn set(&self, key: &DeliveryKey, staff: &str, courier: &str) {
        self.engine()
            .set_delivery_details(key, &details(staff, courier))
            .unwrap();
    }
}

fn key(customer: &str, day: i8) -> DeliveryKey {
    DeliveryKey {
        customer: customer.to_owned(),
        delivery_date: date(2026, 12, day),
    }
}

/// Empty text means not set.
fn details(staff: &str, courier: &str) -> DeliveryDetails {
    let name = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    DeliveryDetails {
        responsible_staff: name(staff),
        courier: name(courier),
    }
}

const BOTH: &str = "17 Desember 2026\nPenanggung jawab: Budi\nKurir: BSA";

#[test]
fn names_set_before_upload_label_the_delivery_under_its_date() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 2);
    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    world.engine().upload_pass().unwrap();

    assert_eq!(world.labels("Puskesmas Ubung"), [BOTH]);
}

#[test]
fn only_the_names_that_are_set_get_a_line() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-15", "IMG", 1);
    world.photos("Puskesmas Ubung", "2026-12-16", "IMG", 1);
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 1);
    world.set(&key("Puskesmas Ubung", 15), "Budi", "");
    world.set(&key("Puskesmas Ubung", 16), "", "BSA");

    world.engine().upload_pass().unwrap();

    assert_eq!(
        world.labels("Puskesmas Ubung"),
        [
            "15 Desember 2026\nPenanggung jawab: Budi",
            "16 Desember 2026\nKurir: BSA",
            "17 Desember 2026",
        ]
    );
}

#[test]
fn names_set_after_upload_edit_the_delivery_message_in_place() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 2);
    world.engine().upload_pass().unwrap();
    assert_eq!(world.labels("Puskesmas Ubung"), ["17 Desember 2026"]);

    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    assert_eq!(world.labels("Puskesmas Ubung"), [BOTH]);
}

#[test]
fn late_photos_go_up_with_the_current_names() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 1);
    world.set(&key("Puskesmas Ubung", 17), "Ani", "");
    world.engine().upload_pass().unwrap();
    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    world.photos("Puskesmas Ubung", "2026-12-17", "LATE", 1);
    world.engine().upload_pass().unwrap();

    assert_eq!(world.labels("Puskesmas Ubung"), [BOTH, BOTH]);
}

#[test]
fn clearing_the_names_leaves_the_date_alone() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 1);
    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");
    world.engine().upload_pass().unwrap();

    world.set(&key("Puskesmas Ubung", 17), "", "");

    assert_eq!(world.labels("Puskesmas Ubung"), ["17 Desember 2026"]);
    assert_eq!(
        world
            .engine()
            .delivery_details(&key("Puskesmas Ubung", 17))
            .unwrap(),
        details("", "")
    );
}

#[test]
fn every_message_of_a_split_delivery_is_edited_and_no_other_delivery() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 23);
    world.photos("Puskesmas Ubung", "2026-12-16", "IMG", 1);
    world.photos("RS Sanglah", "2026-12-17", "IMG", 1);
    world.engine().upload_pass().unwrap();
    assert_eq!(world.labels("Puskesmas Ubung").len(), 4);

    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    assert_eq!(
        world.labels("Puskesmas Ubung"),
        ["16 Desember 2026", BOTH, BOTH, BOTH]
    );
    assert_eq!(world.labels("RS Sanglah"), ["17 Desember 2026"]);
}

#[test]
fn changing_names_never_uploads_or_creates_anything() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 1);

    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    assert!(world.forum.customer_posts().is_empty());
}

#[test]
fn names_are_read_back_trimmed_and_on_one_line() {
    let world = World::new();
    world
        .engine()
        .set_delivery_details(
            &key("Puskesmas Ubung", 17),
            &details("  Budi \n Santoso ", "   "),
        )
        .unwrap();

    assert_eq!(
        world
            .engine()
            .delivery_details(&key("Puskesmas Ubung", 17))
            .unwrap(),
        details("Budi Santoso", "")
    );
}

#[test]
fn an_edit_discord_refuses_is_retried_by_the_next_upload_pass() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 1);
    world.engine().upload_pass().unwrap();
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("offline".into()));

    let error = world
        .engine()
        .set_delivery_details(&key("Puskesmas Ubung", 17), &details("Budi", "BSA"))
        .unwrap_err();

    assert_eq!(error.notice().key, keys::ERROR_DISCORD_UNAVAILABLE);
    assert_eq!(error.delivery(), Some(&key("Puskesmas Ubung", 17)));
    assert_eq!(world.labels("Puskesmas Ubung"), ["17 Desember 2026"]);
    assert_eq!(
        world
            .engine()
            .delivery_details(&key("Puskesmas Ubung", 17))
            .unwrap(),
        details("Budi", "BSA"),
        "the names are kept"
    );

    world.engine().upload_pass().unwrap();

    assert_eq!(world.labels("Puskesmas Ubung"), [BOTH]);
}

#[test]
fn a_message_deleted_in_discord_does_not_hold_up_the_others() {
    let world = World::new();
    world.photos("Puskesmas Ubung", "2026-12-17", "IMG", 11);
    world.engine().upload_pass().unwrap();
    let post = &world.forum.customer_posts_titled("Puskesmas Ubung")[0];
    world.forum.delete_message(&post.id, &post.messages[1].id);

    world.set(&key("Puskesmas Ubung", 17), "Budi", "BSA");

    assert_eq!(world.labels("Puskesmas Ubung"), [BOTH]);
}

#[test]
fn known_names_offer_every_name_used_before_once() {
    let world = World::new();
    world.set(&key("Puskesmas Ubung", 15), "Budi", "BSA");
    world.set(&key("Puskesmas Ubung", 16), "ani", "BSA");
    world.set(&key("RS Sanglah", 16), "Budi", "JNE");
    world.set(&key("RS Sanglah", 17), "Citra", "");
    world.set(&key("RS Sanglah", 17), "", "");

    assert_eq!(
        world.engine().known_names().unwrap(),
        KnownNames {
            responsible_staff: vec!["ani".into(), "Budi".into()],
            couriers: vec!["BSA".into(), "JNE".into()],
        }
    );
}

#[test]
fn supplier_receipts_take_no_names_and_keep_date_labels() {
    let world = World::new();
    world.photos("PT Kimia Farma", "2026-12-17", "IMG", 1);

    let error = world
        .supplier_engine()
        .set_delivery_details(&key("PT Kimia Farma", 17), &details("Budi", "BSA"))
        .unwrap_err();
    assert_eq!(error.notice().key, keys::ERROR_SUPPLIER_DETAILS);
    world.set(&key("PT Kimia Farma", 17), "Budi", "BSA");

    world.supplier_engine().upload_pass().unwrap();

    assert!(
        world
            .forum
            .customer_posts_titled("PT Kimia Farma")
            .is_empty()
    );
    let posts = world.forum.supplier_posts_titled("PT Kimia Farma");
    assert_eq!(posts.len(), 1, "Supplier Posts: {posts:?}");
    let labels: Vec<_> = posts[0]
        .messages
        .iter()
        .skip(1)
        .map(|m| m.label.clone())
        .collect();
    assert_eq!(labels, ["17 Desember 2026"]);
}

#[test]
fn a_renamed_customer_folder_keeps_its_staff_and_courier_and_its_labels() {
    let world = World::new();
    world.photos("Old", "2026-12-17", "IMG", 1);
    world.engine().upload_pass().unwrap();
    world.set(&key("Old", 17), "Budi", "BSA");
    assert_eq!(world.labels("Old"), [BOTH]);

    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    let engine = world.engine();
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 1);
    engine.decide_customer_rename("New", false).unwrap();

    assert_eq!(
        world.engine().delivery_details(&key("New", 17)).unwrap(),
        details("Budi", "BSA"),
        "the names follow the folder"
    );
    for pass in 0..2 {
        world.engine().upload_pass().unwrap();
        assert_eq!(world.labels("Old"), [BOTH], "after pass {pass}");
    }
}

#[test]
fn renaming_the_folder_and_updating_the_discord_post_keeps_the_labels_too() {
    let world = World::new();
    world.photos("Old", "2026-12-17", "IMG", 1);
    world.engine().upload_pass().unwrap();
    world.set(&key("Old", 17), "Budi", "BSA");
    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    let engine = world.engine();
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 1);
    engine.decide_customer_rename("New", true).unwrap();

    for pass in 0..2 {
        world.engine().upload_pass().unwrap();
        assert_eq!(world.labels("New"), [BOTH], "after pass {pass}");
    }
}

#[test]
fn names_left_under_a_renamed_folders_old_name_are_moved_by_the_migration() {
    use warehouse_delivery_proof::database::{MIGRATIONS, checksum};
    let world = World::new();
    let db = rusqlite::Connection::open(world.ledger_path()).unwrap();
    db.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))) STRICT;").unwrap();
    for migration in MIGRATIONS.iter().take_while(|m| m.version <= 8) {
        db.execute_batch(migration.sql).unwrap();
        db.execute(
            "INSERT INTO schema_migrations(version, name, checksum) VALUES (?1, ?2, ?3)",
            (migration.version, migration.name, checksum(migration.sql)),
        )
        .unwrap();
    }
    // As the app left a folder renamed from Old to New before the fix.
    db.execute_batch(
        "INSERT INTO customer_posts(customer, post_id) VALUES ('Old', 'P'), ('New', 'P'), ('Other', 'Q');
         INSERT INTO customer_links(post_id, folder_name, marker_written) VALUES ('P', 'New', 1), ('Q', 'Other', 1);
         INSERT INTO delivery_staff VALUES ('Old', '2026-12-17', 'Budi'), ('Other', '2026-12-17', 'Wayan');
         INSERT INTO delivery_couriers VALUES ('Old', '2026-12-17', 'BSA');",
    )
    .unwrap();
    drop(db);

    let engine = world.engine();
    assert_eq!(
        engine.delivery_details(&key("New", 17)).unwrap(),
        details("Budi", "BSA")
    );
    assert_eq!(
        engine.delivery_details(&key("Old", 17)).unwrap(),
        details("", "")
    );
    assert_eq!(
        engine.delivery_details(&key("Other", 17)).unwrap(),
        details("Wayan", ""),
        "a folder that was never renamed is left alone"
    );
}
