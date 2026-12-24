//! Supplier folder identity through the engine's public interface: the
//! `.metadata` marker, renames, missing and altered markers, copied markers,
//! migrated Supplier history, and Customer and Supplier identities staying
//! apart. Runs against the in-memory Proof Forum fake.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::civil::date;
use tempfile::TempDir;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::proof_forum::ProofForum;
use warehouse_delivery_proof::proof_forum::fake::{FakeCustomerPost, FakeProofForum};
use warehouse_delivery_proof::upload_engine::{IdentityProblem, UploadEngine};

struct World {
    proof_folder: TempDir,
    supplier_folder: TempDir,
    data_folder: TempDir,
    forum: Arc<FakeProofForum>,
}

impl World {
    fn new() -> Self {
        Self {
            proof_folder: TempDir::new().unwrap(),
            supplier_folder: TempDir::new().unwrap(),
            data_folder: TempDir::new().unwrap(),
            forum: Arc::new(FakeProofForum::new()),
        }
    }

    fn ledger_path(&self) -> PathBuf {
        self.data_folder
            .path()
            .join("warehouse-delivery-proof.sqlite3")
    }

    /// A fresh Customer engine: a new one per call is an app restart.
    fn engine(&self) -> UploadEngine {
        UploadEngine::new(
            self.proof_folder.path(),
            self.forum.clone(),
            self.ledger_path(),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    /// A fresh Supplier engine over the same database.
    fn supplier_engine(&self) -> UploadEngine {
        UploadEngine::new_supplier(
            self.supplier_folder.path(),
            self.forum.clone(),
            self.ledger_path(),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    fn put(&self, relative: &str) -> PathBuf {
        put(self.proof_folder.path(), relative)
    }

    fn put_supplier(&self, relative: &str) -> PathBuf {
        put(self.supplier_folder.path(), relative)
    }

    fn supplier(&self, name: &str) -> PathBuf {
        self.supplier_folder.path().join(name)
    }

    fn marker(&self, supplier: &str) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.supplier(supplier).join(".metadata")).unwrap())
            .unwrap()
    }

    fn supplier_post(&self, title: &str) -> FakeCustomerPost {
        let mut posts = self.forum.supplier_posts_titled(title);
        assert_eq!(posts.len(), 1, "Supplier Posts titled {title:?}: {posts:?}");
        posts.remove(0)
    }

    fn supplier_attachments(&self) -> usize {
        self.forum
            .supplier_posts()
            .iter()
            .flat_map(|p| &p.messages)
            .map(|m| m.attachments.len())
            .sum()
    }
}

fn put(root: &Path, relative: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/red-8x6.jpg"),
        &path,
    )
    .unwrap();
    path
}

#[test]
fn an_uploaded_supplier_folder_gets_a_marker_naming_its_supplier_post() {
    let world = World::new();
    world.put_supplier("CV Maju Jaya/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();

    let marker = world.marker("CV Maju Jaya");
    assert_eq!(marker["version"], 1);
    assert_eq!(marker["post_id"], world.supplier_post("CV Maju Jaya").id.0);
    assert_eq!(marker["folder_name"], "CV Maju Jaya");
    assert!(
        marker["integrity"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert!(
        world
            .supplier_engine()
            .scan()
            .unwrap()
            .identity_warnings
            .is_empty()
    );
}

#[test]
fn a_new_supplier_folder_never_uploaded_has_no_rename_notice() {
    let world = World::new();
    world.put_supplier("CV Baru/2026-12-17/a.jpg");
    assert!(
        world
            .supplier_engine()
            .scan()
            .unwrap()
            .identity_warnings
            .is_empty()
    );
}

#[test]
fn a_renamed_supplier_folder_updates_the_supplier_post_only_after_the_decision() {
    let world = World::new();
    world.put_supplier("CV Lama/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    fs::rename(world.supplier("CV Lama"), world.supplier("CV Baru")).unwrap();

    let engine = world.supplier_engine();
    let scan = engine.scan().unwrap();
    assert_eq!(scan.identity_warnings.len(), 1);
    assert_eq!(
        scan.identity_warnings[0].problem,
        IdentityProblem::Renamed {
            old_name: "CV Lama".into(),
            kept: false
        }
    );
    assert_eq!(scan.deliveries[0].uploaded_photos.len(), 1);
    assert_eq!(
        engine.upload_pass().unwrap_err().notice().key,
        "error-supplier-identity"
    );
    assert_eq!(world.supplier_post("CV Lama").title, "CV Lama");

    engine.decide_customer_rename("CV Baru", true).unwrap();
    assert_eq!(world.supplier_post("CV Baru").messages.len(), 2);
    assert!(world.forum.customer_posts().is_empty());
    assert_eq!(world.marker("CV Baru")["folder_name"], "CV Baru");
    assert!(
        world
            .supplier_engine()
            .scan()
            .unwrap()
            .identity_warnings
            .is_empty()
    );
    assert_eq!(
        world
            .supplier_engine()
            .upload_pass()
            .unwrap()
            .uploaded_photos,
        0
    );
    assert_eq!(world.supplier_attachments(), 1);
}

#[test]
fn keeping_the_discord_name_leaves_the_supplier_mismatch_visible_but_uploads() {
    let world = World::new();
    world.put_supplier("CV Lama/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    fs::rename(world.supplier("CV Lama"), world.supplier("CV Baru")).unwrap();
    world.put_supplier("CV Baru/2026-12-18/b.jpg");

    world
        .supplier_engine()
        .decide_customer_rename("CV Baru", false)
        .unwrap();
    let scan = world.supplier_engine().scan().unwrap();
    assert_eq!(
        scan.identity_warnings[0].problem,
        IdentityProblem::Renamed {
            old_name: "CV Lama".into(),
            kept: true
        }
    );
    let report = world.supplier_engine().upload_pass().unwrap();
    assert_eq!(report.uploaded_photos, 1, "only the new arrival goes up");
    let post = world.supplier_post("CV Lama");
    assert_eq!(post.messages.len(), 3);
}

#[test]
fn a_missing_supplier_marker_blocks_uploads_until_restored() {
    let world = World::new();
    world.put_supplier("CV Maju/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    let marker = world.marker("CV Maju");
    fs::remove_file(world.supplier("CV Maju").join(".metadata")).unwrap();

    let engine = world.supplier_engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].problem, IdentityProblem::MissingMarker);
    assert!(warnings[0].can_restore);
    assert!(engine.upload_pass().is_err());
    assert_eq!(
        world.supplier_engine().scan().unwrap().identity_warnings,
        warnings
    );

    engine.restore_customer_marker("CV Maju").unwrap();
    assert_eq!(world.marker("CV Maju"), marker);
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.supplier_attachments(), 1);
}

#[test]
fn an_altered_supplier_marker_blocks_uploads_until_restored() {
    let world = World::new();
    world.put_supplier("CV Maju/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    let path = world.supplier("CV Maju").join(".metadata");
    let mut marker = world.marker("CV Maju");
    marker["folder_name"] = "Accidentally changed".into();
    fs::write(path, serde_json::to_vec(&marker).unwrap()).unwrap();

    let engine = world.supplier_engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert_eq!(warnings[0].problem, IdentityProblem::AlteredMarker);
    assert!(warnings[0].can_restore);
    assert!(engine.upload_pass().is_err());
    engine.restore_customer_marker("CV Maju").unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
}

#[test]
fn a_copied_supplier_marker_is_a_conflict_and_nothing_uploads() {
    let world = World::new();
    world.put_supplier("CV Satu/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    world.put_supplier("CV Dua/2026-12-17/b.jpg");
    fs::copy(
        world.supplier("CV Satu").join(".metadata"),
        world.supplier("CV Dua").join(".metadata"),
    )
    .unwrap();

    let engine = world.supplier_engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|w| w.problem == IdentityProblem::DuplicatePost)
    );
    assert!(engine.upload_pass().is_err());
    assert_eq!(world.forum.supplier_posts().len(), 1);
    assert_eq!(world.supplier_attachments(), 1);

    fs::remove_file(world.supplier("CV Dua").join(".metadata")).unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
    assert_eq!(world.forum.supplier_posts().len(), 2);
}

#[test]
fn a_missing_supplier_folder_can_be_acknowledged_keeping_its_history() {
    let world = World::new();
    world.put_supplier("CV Maju/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    let moved = world.data_folder.path().join("CV Maju");
    fs::rename(world.supplier("CV Maju"), &moved).unwrap();

    let engine = world.supplier_engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].customer, "CV Maju");
    assert_eq!(warnings[0].problem, IdentityProblem::MissingFolder);
    engine.acknowledge_missing_customer("CV Maju").unwrap();
    assert!(
        world
            .supplier_engine()
            .scan()
            .unwrap()
            .identity_warnings
            .is_empty()
    );

    fs::rename(&moved, world.supplier("CV Maju")).unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.supplier_attachments(), 1);
}

#[test]
fn a_renamed_supplier_folder_without_its_marker_is_relinked_explicitly() {
    let world = World::new();
    world.put_supplier("CV Lama/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    let post = world.supplier_post("CV Lama").id;
    fs::rename(world.supplier("CV Lama"), world.supplier("CV Baru")).unwrap();
    fs::remove_file(world.supplier("CV Baru").join(".metadata")).unwrap();

    let engine = world.supplier_engine();
    let scan = engine.scan().unwrap();
    assert!(!scan.identity_warnings.is_empty());
    assert_eq!(
        scan.identity_candidates
            .iter()
            .map(|p| &p.id)
            .collect::<Vec<_>>(),
        [&post],
        "candidates come from the Supplier Proof Forum"
    );
    assert!(engine.upload_pass().is_err());
    engine.resolve_customer_identity("CV Baru", &post).unwrap();
    let scan = engine.scan().unwrap();
    assert!(scan.identity_warnings.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos.len(), 1);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.supplier_attachments(), 1);
}

#[test]
fn customer_and_supplier_identities_stay_apart() {
    let world = World::new();
    world.put("Toko Abadi/2026-12-17/a.jpg");
    world.put_supplier("Toko Abadi/2026-12-17/a.jpg");
    world.engine().upload_pass().unwrap();
    world.supplier_engine().upload_pass().unwrap();
    let customer_marker: serde_json::Value = serde_json::from_slice(
        &fs::read(world.proof_folder.path().join("Toko Abadi/.metadata")).unwrap(),
    )
    .unwrap();
    assert_ne!(
        customer_marker["post_id"],
        world.marker("Toko Abadi")["post_id"]
    );

    // A Customer marker copied into a Supplier folder names no Supplier Post.
    world.put_supplier("PT Salinan/2026-12-17/a.jpg");
    fs::copy(
        world.proof_folder.path().join("Toko Abadi/.metadata"),
        world.supplier("PT Salinan").join(".metadata"),
    )
    .unwrap();
    let supplier_warnings = world.supplier_engine().scan().unwrap().identity_warnings;
    assert_eq!(supplier_warnings.len(), 1);
    assert_eq!(supplier_warnings[0].problem, IdentityProblem::UnknownPost);
    assert!(world.supplier_engine().upload_pass().is_err());

    // A Supplier identity problem never blocks Customer uploads.
    world.put("Toko Abadi/2026-12-18/b.jpg");
    assert!(world.engine().scan().unwrap().identity_warnings.is_empty());
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 1);

    // Nor does a Customer identity problem block Supplier uploads.
    fs::remove_dir_all(world.supplier("PT Salinan")).unwrap();
    fs::remove_file(world.proof_folder.path().join("Toko Abadi/.metadata")).unwrap();
    assert!(!world.engine().scan().unwrap().identity_warnings.is_empty());
    world.put_supplier("Toko Abadi/2026-12-18/b.jpg");
    assert!(
        world
            .supplier_engine()
            .scan()
            .unwrap()
            .identity_warnings
            .is_empty()
    );
    assert_eq!(
        world
            .supplier_engine()
            .upload_pass()
            .unwrap()
            .uploaded_photos,
        1
    );

    // Acknowledging a missing Supplier folder dismisses nothing for the
    // Customer of the same name.
    world
        .engine()
        .restore_customer_marker("Toko Abadi")
        .unwrap();
    let moved = world.data_folder.path().join("Toko Abadi");
    fs::rename(world.supplier("Toko Abadi"), &moved).unwrap();
    world
        .supplier_engine()
        .acknowledge_missing_customer("Toko Abadi")
        .unwrap();
    let customer = world.proof_folder.path().join("Toko Abadi");
    fs::rename(&customer, world.data_folder.path().join("customer")).unwrap();
    let warnings = world.engine().scan().unwrap().identity_warnings;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].problem, IdentityProblem::MissingFolder);
}

#[test]
fn supplier_engine_offers_no_customer_name_similarity_decisions() {
    let world = World::new();
    world.put_supplier("toko abadi/2026-12-17/a.jpg");
    world
        .forum
        .create_supplier_post("Toko Abadi", "Toko Abadi")
        .unwrap();
    let engine = world.supplier_engine();
    assert!(engine.scan().unwrap().customer_name_warnings.is_empty());
    assert!(engine.decide_similar_customer("toko abadi", None).is_err());
}

/// A database as the app left it before Supplier identity: every migration
/// up to and including `0007_delivery_courier.sql`.
fn database_before_supplier_identity(path: &Path) -> rusqlite::Connection {
    use warehouse_delivery_proof::database::{MIGRATIONS, checksum};
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))) STRICT;").unwrap();
    for migration in MIGRATIONS.iter().take_while(|m| m.version <= 7) {
        db.execute_batch(migration.sql).unwrap();
        db.execute(
            "INSERT INTO schema_migrations(version, name, checksum) VALUES (?1, ?2, ?3)",
            (migration.version, migration.name, checksum(migration.sql)),
        )
        .unwrap();
    }
    db
}

fn record_supplier_upload(db: &rusqlite::Connection, supplier: &str, photo: &Path, post: &str) {
    use sha2::{Digest, Sha256};
    let hash = format!("{:x}", Sha256::digest(fs::read(photo).unwrap()));
    db.execute(
        "INSERT INTO uploaded_photos(customer, delivery_date, content_hash, message_id, attachment_id, local_path, post_id, namespace) VALUES (?1, '2026-12-17', ?2, 'message', 'attachment', ?3, ?4, 'supplier')",
        (supplier, hash, photo.to_string_lossy().as_ref(), post),
    )
    .unwrap();
}

#[test]
fn existing_supplier_uploads_are_linked_by_the_migration_without_reuploading() {
    let world = World::new();
    let photo = world.put_supplier("CV Maju/2026-12-17/a.jpg");
    // A Customer folder of the same name with no history of its own.
    world.put("CV Maju/2026-12-17/a.jpg");
    let post = world
        .forum
        .create_supplier_post("CV Maju", "CV Maju")
        .unwrap();
    let db = database_before_supplier_identity(&world.ledger_path());
    db.execute(
        "INSERT INTO supplier_posts(supplier, post_id) VALUES ('CV Maju', ?1)",
        [&post.id.0],
    )
    .unwrap();
    record_supplier_upload(&db, "CV Maju", &photo, &post.id.0);
    drop(db);

    let engine = world.supplier_engine();
    let scan = engine.scan().unwrap();
    assert!(scan.identity_warnings.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos, vec![photo]);
    assert_eq!(world.marker("CV Maju")["post_id"], post.id.0);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.supplier_attachments(), 0);

    // Supplier history is no Customer history.
    assert!(world.engine().scan().unwrap().identity_warnings.is_empty());
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 1);
}

#[test]
fn ambiguous_supplier_history_needs_a_staff_decision() {
    let world = World::new();
    let first = world.put_supplier("CV Satu/2026-12-17/a.jpg");
    let post = world
        .forum
        .create_supplier_post("CV Satu", "CV Satu")
        .unwrap();
    let db = database_before_supplier_identity(&world.ledger_path());
    // Two Suppliers recorded with one post: neither can be linked safely.
    for supplier in ["CV Satu", "CV Dua"] {
        db.execute(
            "INSERT INTO supplier_posts(supplier, post_id) VALUES (?1, ?2)",
            (supplier, &post.id.0),
        )
        .unwrap();
    }
    record_supplier_upload(&db, "CV Satu", &first, &post.id.0);
    drop(db);

    let engine = world.supplier_engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert!(
        warnings
            .iter()
            .any(|w| w.customer == "CV Satu" && w.problem == IdentityProblem::AmbiguousHistory),
        "{warnings:?}"
    );
    assert!(engine.upload_pass().is_err());
    assert!(!world.supplier("CV Satu").join(".metadata").exists());

    engine
        .resolve_customer_identity("CV Satu", &post.id)
        .unwrap();
    let scan = engine.scan().unwrap();
    assert!(
        scan.identity_warnings.is_empty(),
        "{:?}",
        scan.identity_warnings
    );
    assert_eq!(scan.deliveries[0].uploaded_photos, vec![first]);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
}

#[test]
fn free_space_refuses_on_a_supplier_with_an_identity_notice_and_keeps_its_folder() {
    use warehouse_delivery_proof::upload_engine::DeliveryKey;
    let world = World::new();
    let photo = world.put_supplier("CV Maju/2026-12-17/a.jpg");
    world.supplier_engine().upload_pass().unwrap();
    fs::remove_file(world.supplier("CV Maju").join(".metadata")).unwrap();
    let key = DeliveryKey {
        customer: "CV Maju".into(),
        delivery_date: date(2026, 12, 17),
    };

    let engine = world.supplier_engine();
    assert_eq!(
        engine.verify(&key).unwrap_err().notice().key,
        "error-supplier-identity"
    );
    assert_eq!(
        engine.free_space(&key).unwrap_err().notice().key,
        "error-supplier-identity"
    );
    assert!(photo.is_file());

    engine.restore_customer_marker("CV Maju").unwrap();
    assert_eq!(engine.free_space(&key).unwrap().deleted_photos, 1);
    assert!(!photo.exists());
    assert!(world.supplier("CV Maju").join(".metadata").is_file());
}
