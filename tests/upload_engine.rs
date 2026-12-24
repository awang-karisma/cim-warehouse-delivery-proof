//! Upload engine tests through its public interface: a temporary Proof
//! Folder, the in-memory Proof Forum fake, a temporary upload ledger and a
//! fixed clock. They assert what lands in Discord (Customer Posts, labels,
//! attachments) and what scan reports, never ledger layout.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::civil::date;
use tempfile::TempDir;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::notice::keys;
use warehouse_delivery_proof::proof_forum::fake::{FakeCustomerPost, FakeProofForum};
use warehouse_delivery_proof::proof_forum::{ProofForum, ProofForumError, UploadLimits};
use warehouse_delivery_proof::upload_engine::{DeliveryKey, UploadEngine};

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

    /// A fresh engine over the same folders: a new one per call is an app restart.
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
            self.supplier_folder.path(),
            self.forum.clone(),
            self.ledger_path(),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    /// Copies a fixture photo to `relative` inside the Supplier Folder.
    fn put_supplier(&self, relative: &str, fixture: &str) -> PathBuf {
        let path = self.supplier_folder.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixture_path(fixture), &path).unwrap();
        path
    }

    /// Copies a fixture photo to `relative` inside the Proof Folder.
    fn put(&self, relative: &str, fixture: &str) -> PathBuf {
        let path = self.proof_folder.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixture_path(fixture), &path).unwrap();
        path
    }

    fn put_bytes(&self, relative: &str, bytes: &[u8]) {
        let path = self.proof_folder.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn post(&self, title: &str) -> FakeCustomerPost {
        let mut posts = self.forum.customer_posts_titled(title);
        assert_eq!(posts.len(), 1, "Customer Posts titled {title:?}: {posts:?}");
        posts.remove(0)
    }

    /// The photo messages of a Customer Post (after its first message), as
    /// (label, attachment file names).
    fn photo_messages(&self, title: &str) -> Vec<(String, Vec<String>)> {
        self.post(title)
            .messages
            .into_iter()
            .skip(1)
            .map(|m| {
                let mut names: Vec<_> = m.attachments.into_iter().map(|a| a.file_name).collect();
                names.sort();
                (m.label, names)
            })
            .collect()
    }

    fn attachment_count(&self) -> usize {
        self.forum
            .customer_posts()
            .iter()
            .flat_map(|p| &p.messages)
            .map(|m| m.attachments.len())
            .sum()
    }
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn unplaced_photos_are_reported_and_never_uploaded() {
    use warehouse_delivery_proof::upload_engine::UnplacedReason;

    let world = World::new();
    let root = world.put("root.JPG", "red-8x6.jpg");
    let customer = world.put("Customer/direct.png", "red-8x6.jpg");
    let invalid = world.put("Customer/not-a-date/a.jpg", "red-8x6.jpg");
    let impossible = world.put("Customer/2026-02-30/a.jpg", "red-8x6.jpg");
    let future = world.put("Customer/2026-12-19/a.jpg", "red-8x6.jpg");
    let deep = world.put("Customer/2026-12-17/nested/a.jpg", "red-8x6.jpg");
    let long = world.put(
        &format!("{}/2026-12-17/a.jpg", "x".repeat(101)),
        "red-8x6.jpg",
    );
    let valid = world.put("Customer/2026-12-17/valid.JPG", "blue-8x6.jpg");
    world.put_bytes("Customer/2026-12-17/video.mp4", b"video");
    world.put_bytes("Customer/2026-12-17/.hidden.jpg", b"hidden");
    world.put_bytes("Customer/2026-12-17/Thumbs.db", b"thumb");
    world.put_bytes("Customer/2026-12-17/desktop.ini", b"config");
    world.put_bytes("Customer/2026-12-17/.DS_Store", b"metadata");

    let scan = world.engine().scan().unwrap();
    for (path, reason) in [
        (root, UnplacedReason::Root),
        (customer, UnplacedReason::CustomerFolder),
        (invalid, UnplacedReason::InvalidDateFormat),
        (impossible, UnplacedReason::ImpossibleDate),
        (future, UnplacedReason::FutureDate),
        (deep, UnplacedReason::TooDeep),
        (long, UnplacedReason::CustomerNameTooLong),
    ] {
        assert!(
            scan.unplaced_photos
                .iter()
                .any(|p| p.path == path && p.reason == reason)
        );
    }
    assert_eq!(scan.unplaced_photos.len(), 7);
    assert_eq!(scan.deliveries[0].pending_photos, [valid]);
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 1);
    assert_eq!(world.attachment_count(), 1);
}

#[test]
fn scan_warns_about_near_names_including_archived_posts_without_merging() {
    let world = World::new();
    let post = world
        .forum
        .create_customer_post("Puskesmas Ubung", "first")
        .unwrap();
    world.forum.archive(&post.id);
    world.put(" puskesmas   UBUNG /2026-12-17/a.jpg", "red-8x6.jpg");
    let engine = world.engine();

    let scan = engine.scan().unwrap();
    assert_eq!(scan.customer_name_warnings.len(), 1);
    assert_eq!(
        scan.customer_name_warnings[0].customer,
        " puskesmas   UBUNG "
    );
    assert_eq!(
        scan.customer_name_warnings[0].existing_title,
        "Puskesmas Ubung"
    );
    assert!(scan.customer_name_warning_error.is_none());

    assert!(engine.upload_pass().is_err());
    engine
        .decide_similar_customer(" puskesmas   UBUNG ", None)
        .unwrap();
    world.engine().upload_pass().unwrap();
    assert_eq!(world.photo_messages("Puskesmas Ubung").len(), 0);
    assert_eq!(world.photo_messages(" puskesmas   UBUNG ").len(), 1);
    assert!(engine.scan().unwrap().customer_name_warnings.is_empty());
}

#[test]
fn similar_customer_can_be_explicitly_linked_to_existing_post() {
    let world = World::new();
    let post = world
        .forum
        .create_customer_post("Customer", "first")
        .unwrap();
    world.put("customer/2026-12-17/a.jpg", "red-8x6.jpg");
    let engine = world.engine();
    assert!(engine.upload_pass().is_err());
    engine
        .decide_similar_customer("customer", Some(&post.id))
        .unwrap();
    world.engine().upload_pass().unwrap();
    assert_eq!(world.forum.customer_posts().len(), 1);
    assert_eq!(world.photo_messages("Customer").len(), 1);
}

#[test]
fn scan_keeps_local_results_when_warning_lookup_fails_and_refreshes() {
    let world = World::new();
    world
        .forum
        .create_customer_post("CUSTOMER", "first")
        .unwrap();
    let unplaced = world.put("root.jpg", "red-8x6.jpg");
    world.put("Customer/2026-12-17/a.jpg", "red-8x6.jpg");
    let engine = world.engine();
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("offline".into()));

    let offline = engine.scan().unwrap();
    assert_eq!(offline.deliveries.len(), 1);
    assert_eq!(offline.unplaced_photos[0].path, unplaced);
    assert_eq!(
        offline.customer_name_warning_error.unwrap().notice().key,
        keys::ERROR_DISCORD_UNAVAILABLE
    );
    assert!(offline.customer_name_warnings.is_empty());

    fs::remove_file(unplaced).unwrap();
    let online = engine.scan().unwrap();
    assert!(online.unplaced_photos.is_empty());
    assert!(online.customer_name_warning_error.is_none());
    assert_eq!(online.customer_name_warnings[0].customer, "Customer");
    assert_eq!(online.customer_name_warnings[0].existing_title, "CUSTOMER");
}

#[test]
fn identity_attention_detects_renames_and_reports_discord_lookup_failures() {
    let world = World::new();
    world.put("Old/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    let engine = world.engine();
    let attention = engine.scan_identity_attention().unwrap();
    assert_eq!(attention.identity_warnings.len(), 1);
    assert_eq!(attention.identity_warnings[0].customer, "New");
    let posts = world.forum.customer_posts();
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("offline".into()));
    let offline = engine.scan_identity_attention().unwrap();
    assert_eq!(offline.identity_warnings, attention.identity_warnings);
    assert!(offline.customer_name_warning_error.is_some());
    assert_eq!(world.forum.customer_posts(), posts);
}

#[cfg(target_os = "linux")]
#[test]
fn identity_attention_does_not_read_photo_bytes() {
    use std::os::unix::fs::symlink;
    let world = World::new();
    let folder = world.proof_folder.path().join("Customer/2026-12-17");
    fs::create_dir_all(&folder).unwrap();
    symlink("/proc/self/mem", folder.join("unreadable.jpg")).unwrap();
    assert!(world.engine().scan().is_err());
    let attention = world.engine().scan_identity_attention().unwrap();
    assert!(attention.identity_warnings.is_empty());
    assert!(attention.customer_name_warning_error.is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn folder_attention_lists_folders_and_unplaced_photos_without_reading_photos_or_discord() {
    use std::os::unix::fs::symlink;
    use warehouse_delivery_proof::upload_engine::{FolderAttention, UnplacedPhoto, UnplacedReason};
    let world = World::new();
    let root = world.put("root.jpg", "red-8x6.jpg");
    let folder = world.proof_folder.path().join("Customer/2026-12-17");
    fs::create_dir_all(&folder).unwrap();
    symlink("/proc/self/mem", folder.join("unreadable.jpg")).unwrap();
    fs::create_dir_all(world.proof_folder.path().join("Empty")).unwrap();
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("offline".into()));

    let mut attention = world.engine().scan_folder_attention().unwrap();
    attention.folders.sort();
    assert_eq!(
        attention,
        FolderAttention {
            folders: names(&["Customer", "Empty"]),
            unplaced_photos: vec![UnplacedPhoto {
                path: root,
                reason: UnplacedReason::Root,
            }],
        }
    );
    assert!(
        world.forum.list_customer_posts().is_err(),
        "Discord was not asked"
    );
    let supplier = world.put_supplier("CV Maju/loose.jpg", "red-8x6.jpg");
    assert_eq!(
        world.supplier_engine().scan_folder_attention().unwrap(),
        FolderAttention {
            folders: names(&["CV Maju"]),
            unplaced_photos: vec![UnplacedPhoto {
                path: supplier,
                reason: UnplacedReason::CustomerFolder,
            }],
        }
    );
}

#[test]
fn first_pass_creates_the_customer_post_and_posts_the_delivery_labelled_in_indonesian() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/IMG_0002.png", "green-6x8.png");

    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 2);
    assert_eq!(report.deliveries, 1);
    assert_eq!(report.notice().key, keys::UPLOAD_RESULT_UPLOADED);
    assert_eq!(report.notice().get("photos").as_deref(), Some("2"));
    assert_eq!(report.notice().get("deliveries").as_deref(), Some("1"));
    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [(
            "17 Desember 2026".to_owned(),
            names(&["IMG_0001.jpg", "IMG_0002.png"])
        )]
    );
    let post = world.post("Puskesmas Ubung");
    let attached = &post.messages[1].attachments;
    let original = fs::read(fixture_path("red-8x6.jpg")).unwrap();
    assert!(
        attached
            .iter()
            .any(|a| a.file_name == "IMG_0001.jpg" && a.bytes == original),
        "photo bytes are uploaded unchanged"
    );
}

#[test]
fn uses_the_existing_customer_post_with_the_exact_title() {
    let world = World::new();
    world
        .forum
        .create_customer_post("puskesmas ubung", "puskesmas ubung")
        .unwrap();
    world
        .forum
        .create_customer_post("Puskesmas Ubung", "Puskesmas Ubung")
        .unwrap();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();

    assert_eq!(world.forum.customer_posts().len(), 2, "no new post");
    assert_eq!(world.photo_messages("Puskesmas Ubung").len(), 1);
    assert_eq!(world.photo_messages("puskesmas ubung").len(), 0);
}

#[test]
fn finds_an_archived_customer_post() {
    let world = World::new();
    let archived = world
        .forum
        .create_customer_post("RS Sanglah", "RS Sanglah")
        .unwrap();
    world.forum.archive(&archived.id);
    world.put("RS Sanglah/2026-01-05/IMG_0001.jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();

    assert_eq!(world.forum.customer_posts().len(), 1, "no new post");
    assert_eq!(
        world.photo_messages("RS Sanglah"),
        [("5 Januari 2026".to_owned(), names(&["IMG_0001.jpg"]))]
    );
}

#[test]
fn a_second_pass_and_a_restart_upload_nothing_new() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    let engine = world.engine();
    engine.upload_pass().unwrap();

    let again = engine.upload_pass().unwrap();
    assert_eq!(again.uploaded_photos, 0);
    assert_eq!(again.notice().key, keys::UPLOAD_RESULT_NOTHING_PENDING);
    drop(engine);
    let after_restart = world.engine().upload_pass().unwrap();
    assert_eq!(after_restart.uploaded_photos, 0);

    assert_eq!(world.forum.customer_posts().len(), 1);
    assert_eq!(world.photo_messages("Puskesmas Ubung").len(), 1);
}

#[test]
fn renamed_linked_customer_keeps_uploaded_identity() {
    let world = World::new();
    world.put("Old/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let marker: serde_json::Value =
        serde_json::from_slice(&fs::read(world.proof_folder.path().join("Old/.metadata")).unwrap())
            .unwrap();
    assert_eq!(marker["version"], 1);
    assert_eq!(marker["post_id"], world.post("Old").id.0);
    assert_eq!(marker["folder_name"], "Old");
    assert!(
        marker["integrity"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    let engine = world.engine();
    assert_eq!(
        engine.scan().unwrap().deliveries[0].uploaded_photos.len(),
        1
    );
    assert!(engine.upload_pass().is_err());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(
            &fs::read(world.proof_folder.path().join("New/.metadata")).unwrap()
        )
        .unwrap(),
        marker
    );
    fs::remove_file(world.proof_folder.path().join("New/.metadata")).unwrap();
    engine.restore_customer_marker("New").unwrap();
    let restored: serde_json::Value =
        serde_json::from_slice(&fs::read(world.proof_folder.path().join("New/.metadata")).unwrap())
            .unwrap();
    assert_eq!(restored["folder_name"], "Old");
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 1);
    engine.decide_customer_rename("New", false).unwrap();
    assert_eq!(world.engine().scan().unwrap().identity_warnings.len(), 1);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
}

#[test]
fn linked_rename_updates_discord_only_after_explicit_decision() {
    let world = World::new();
    world.put("Old/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    let engine = world.engine();
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 1);
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("offline".into()));
    assert!(engine.decide_customer_rename("New", true).is_err());
    assert_eq!(world.post("Old").title, "Old");
    assert_eq!(world.engine().scan().unwrap().identity_warnings.len(), 1);
    engine.decide_customer_rename("New", true).unwrap();
    assert_eq!(world.post("New").title, "New");
    assert!(world.engine().scan().unwrap().identity_warnings.is_empty());
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 0);
}

#[test]
fn provisional_folder_does_not_generate_rename_notice() {
    let world = World::new();
    world.put("New/2026-12-17/photo.jpg", "red-8x6.jpg");
    assert!(world.engine().scan().unwrap().identity_warnings.is_empty());
}

#[test]
fn missing_customer_marker_warns_until_restored_without_reuploading() {
    let world = World::new();
    world.put("Customer/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    fs::remove_file(world.proof_folder.path().join("Customer/.metadata")).unwrap();

    let engine = world.engine();
    let warnings = engine.scan().unwrap().identity_warnings;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].can_restore);
    assert!(engine.upload_pass().is_err());
    assert_eq!(world.engine().scan().unwrap().identity_warnings, warnings);
    engine.restore_customer_marker("Customer").unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
}

#[test]
fn altered_marker_stays_blocked_until_restored() {
    let world = World::new();
    world.put("Customer/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let path = world.proof_folder.path().join("Customer/.metadata");
    let mut marker: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    marker["folder_name"] = "Accidentally changed".into();
    fs::write(path, serde_json::to_vec(&marker).unwrap()).unwrap();
    let engine = world.engine();
    assert!(engine.scan().unwrap().identity_warnings[0].can_restore);
    assert!(engine.upload_pass().is_err());
    engine.restore_customer_marker("Customer").unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
}

#[test]
fn copied_marker_blocks_upload_until_duplicate_is_removed() {
    let world = World::new();
    world.put("First/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Second/2026-12-17/photo.jpg", "red-8x6.jpg");
    fs::copy(
        world.proof_folder.path().join("First/.metadata"),
        world.proof_folder.path().join("Second/.metadata"),
    )
    .unwrap();
    let engine = world.engine();
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 2);
    assert!(engine.upload_pass().is_err());
    fs::remove_file(world.proof_folder.path().join("Second/.metadata")).unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
}

#[test]
fn renamed_folder_without_marker_requires_explicit_relinking() {
    let world = World::new();
    world.put("Old/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let post = world.post("Old").id;
    fs::rename(
        world.proof_folder.path().join("Old"),
        world.proof_folder.path().join("New"),
    )
    .unwrap();
    fs::remove_file(world.proof_folder.path().join("New/.metadata")).unwrap();
    let engine = world.engine();
    assert!(!engine.scan().unwrap().identity_warnings.is_empty());
    assert!(engine.upload_pass().is_err());
    engine.resolve_customer_identity("New", &post).unwrap();
    let scan = engine.scan().unwrap();
    assert!(scan.identity_warnings.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos.len(), 1);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
}

#[test]
fn acknowledging_missing_folder_preserves_its_upload_history() {
    let world = World::new();
    world.put("Customer/2026-12-17/photo.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let folder = world.proof_folder.path().join("Customer");
    let moved = world.data_folder.path().join("Customer");
    fs::rename(&folder, &moved).unwrap();
    let engine = world.engine();
    assert!(!engine.scan().unwrap().identity_warnings.is_empty());
    engine.acknowledge_missing_customer("Customer").unwrap();
    assert!(world.engine().scan().unwrap().identity_warnings.is_empty());
    fs::rename(&moved, &folder).unwrap();
    assert!(engine.scan().unwrap().identity_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
}

#[test]
fn legacy_upload_is_backfilled_without_a_second_discord_upload() {
    use sha2::{Digest, Sha256};
    use warehouse_delivery_proof::database::{MIGRATIONS, checksum};

    let world = World::new();
    let path = world.put("Customer/2026-12-17/photo.jpg", "red-8x6.jpg");
    let post = world
        .forum
        .create_customer_post("Customer", "Customer")
        .unwrap();
    let db = rusqlite::Connection::open(world.ledger_path()).unwrap();
    db.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))) STRICT;").unwrap();
    db.execute_batch(MIGRATIONS[0].sql).unwrap();
    db.execute(
        "INSERT INTO schema_migrations(version, name, checksum) VALUES (1, ?1, ?2)",
        (MIGRATIONS[0].name, checksum(MIGRATIONS[0].sql)),
    )
    .unwrap();
    db.execute(
        "INSERT INTO customer_posts(customer, post_id) VALUES (?1, ?2)",
        ("Customer", &post.id.0),
    )
    .unwrap();
    let hash = format!("{:x}", Sha256::digest(fs::read(&path).unwrap()));
    db.execute("INSERT INTO uploaded_photos(customer, delivery_date, content_hash, message_id, attachment_id, local_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", ("Customer", "2026-12-17", hash, "message", "attachment", path.to_string_lossy().as_ref())).unwrap();
    drop(db);

    let engine = world.engine();
    let scan = engine.scan().unwrap();
    assert!(scan.identity_warnings.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos, vec![path]);
    assert!(
        world
            .proof_folder
            .path()
            .join("Customer/.metadata")
            .is_file()
    );
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 0);
}

#[test]
fn renamed_legacy_history_without_post_metadata_requires_staff_assignment() {
    use sha2::{Digest, Sha256};
    use warehouse_delivery_proof::database::{MIGRATIONS, checksum};

    let world = World::new();
    let path = world.put("New/2026-12-17/photo.jpg", "red-8x6.jpg");
    let post = world.forum.create_customer_post("Old", "Old").unwrap();
    let db = rusqlite::Connection::open(world.ledger_path()).unwrap();
    db.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))) STRICT;").unwrap();
    db.execute_batch(MIGRATIONS[0].sql).unwrap();
    db.execute(
        "INSERT INTO schema_migrations(version, name, checksum) VALUES (1, ?1, ?2)",
        (MIGRATIONS[0].name, checksum(MIGRATIONS[0].sql)),
    )
    .unwrap();
    let hash = format!("{:x}", Sha256::digest(fs::read(&path).unwrap()));
    db.execute("INSERT INTO uploaded_photos(customer, delivery_date, content_hash, message_id, attachment_id, local_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", ("Old", "2026-12-17", hash, "message", "attachment", path.to_string_lossy().as_ref())).unwrap();
    drop(db);
    let engine = world.engine();
    assert_eq!(engine.scan().unwrap().identity_warnings.len(), 2);
    assert!(engine.upload_pass().is_err());
    engine
        .resolve_historical_identity("Old", "New", &post.id)
        .unwrap();
    let scan = engine.scan().unwrap();
    assert!(scan.identity_warnings.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos, vec![path]);
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
}

#[test]
fn late_photos_go_up_as_a_new_message_with_the_same_label() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");

    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 1);
    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [
            ("17 Desember 2026".to_owned(), names(&["IMG_0001.jpg"])),
            ("17 Desember 2026".to_owned(), names(&["IMG_0002.jpg"])),
        ]
    );
}

#[test]
fn each_delivery_gets_its_own_message_in_its_customer_post() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/a.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-01/b.jpg", "blue-8x6.jpg");
    world.put("Apotek Sehat/2026-12-17/c.jpg", "green-6x8.png");

    let report = world.engine().upload_pass().unwrap();

    assert_eq!((report.uploaded_photos, report.deliveries), (3, 3));
    let mut ubung = world.photo_messages("Puskesmas Ubung");
    ubung.sort();
    assert_eq!(
        ubung,
        [
            ("1 Desember 2026".to_owned(), names(&["b.jpg"])),
            ("17 Desember 2026".to_owned(), names(&["a.jpg"])),
        ]
    );
    assert_eq!(
        world.photo_messages("Apotek Sehat"),
        [("17 Desember 2026".to_owned(), names(&["c.jpg"]))]
    );
}

#[test]
fn only_photos_in_valid_delivery_folders_are_uploaded() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/ok.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/UPPER.JPG", "blue-8x6.jpg");
    world.put_bytes(
        "Puskesmas Ubung/2026-12-17/also.JPEG",
        b"a third, different photo",
    );
    // Not inside a valid Delivery Folder.
    world.put("at-root.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/in-customer-folder.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/17-12-2026/wrong-format.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-7/short-day.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-02-30/impossible.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-19/future.jpg", "red-8x6.jpg");
    world.put(
        "Puskesmas Ubung/2026-12-17/deeper/nested.jpg",
        "red-8x6.jpg",
    );
    world.put("Puskesmas Ubung/2026-12-17 extra/suffix.jpg", "red-8x6.jpg");
    // Not photos, or hidden.
    world.put_bytes("Puskesmas Ubung/2026-12-17/video.mp4", b"not a photo");
    world.put_bytes("Puskesmas Ubung/2026-12-17/Thumbs.db", b"thumbs");
    world.put_bytes("Puskesmas Ubung/2026-12-17/.DS_Store", b"ds");
    world.put("Puskesmas Ubung/2026-12-17/.hidden.jpg", "red-8x6.jpg");
    world.put(".hidden-customer/2026-12-17/x.jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();

    assert_eq!(world.forum.customer_posts().len(), 1);
    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [(
            "17 Desember 2026".to_owned(),
            names(&["UPPER.JPG", "also.JPEG", "ok.jpg"])
        )]
    );
}

#[test]
fn a_delivery_dated_today_is_uploaded() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-18/today.jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();

    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [("18 Desember 2026".to_owned(), names(&["today.jpg"]))]
    );
}

#[test]
fn a_failed_upload_records_nothing_and_the_next_pass_uploads_it() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world
        .forum
        .fail_next_post_message(ProofForumError::Unavailable("connection reset".into()));

    let error = world.engine().upload_pass().unwrap_err();
    assert_eq!(error.notice().key, keys::ERROR_DISCORD_UNAVAILABLE);
    assert_eq!(world.attachment_count(), 0);
    let scan = world.engine().scan().unwrap();
    assert_eq!(scan.deliveries[0].pending_photos.len(), 1);

    let report = world.engine().upload_pass().unwrap();
    assert_eq!(report.uploaded_photos, 1);
    assert_eq!(world.photo_messages("Puskesmas Ubung").len(), 1);
}

#[test]
fn errors_are_message_keys() {
    for (failure, key) in [
        (ProofForumError::Unauthorized, keys::ERROR_UNAUTHORIZED),
        (
            ProofForumError::MissingPermission,
            keys::ERROR_MISSING_PERMISSION,
        ),
        (ProofForumError::NotFound, keys::ERROR_PROOF_FORUM_NOT_FOUND),
        (
            ProofForumError::Unexpected("HTTP 400".into()),
            keys::ERROR_DISCORD_UNEXPECTED,
        ),
    ] {
        let world = World::new();
        world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
        world.forum.fail_next_call(failure.clone());

        let error = world.engine().upload_pass().unwrap_err();

        assert_eq!(error.notice().key, key, "{failure:?}");
        assert!(keys::ALL.contains(&error.notice().key));
    }
}

#[test]
fn an_unreadable_proof_folder_is_a_message_key() {
    let world = World::new();
    let engine = UploadEngine::new(
        world.proof_folder.path().join("missing"),
        world.forum.clone(),
        world.ledger_path(),
        Arc::new(FixedClock(date(2026, 12, 18))),
    );

    let error = engine.upload_pass().unwrap_err();

    assert_eq!(error.notice().key, keys::ERROR_PROOF_FOLDER_UNREADABLE);
    assert!(error.notice().get("path").unwrap().ends_with("missing"));
}

#[test]
fn the_ledger_stays_out_of_the_proof_folder() {
    let world = World::new();
    let photo = world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();

    let mut files = Vec::new();
    let mut stack = vec![world.proof_folder.path().to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    assert_eq!(
        files,
        vec![
            world.proof_folder.path().join("Puskesmas Ubung/.metadata"),
            photo.clone()
        ]
    );
    assert_eq!(
        fs::read(&photo).unwrap(),
        fs::read(fixture_path("red-8x6.jpg")).unwrap()
    );
    assert!(world.ledger_path().exists());
}

#[test]
fn copies_of_one_photo_in_a_delivery_upload_once() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001 (1).jpg", "red-8x6.jpg");

    world.engine().upload_pass().unwrap();
    world.engine().upload_pass().unwrap();

    assert_eq!(world.attachment_count(), 1);
    let scan = world.engine().scan().unwrap();
    assert_eq!(scan.deliveries[0].pending_photos.len(), 0);
    assert_eq!(scan.deliveries[0].uploaded_photos.len(), 2);
}

#[test]
fn scan_reports_pending_then_uploaded_photos() {
    let world = World::new();
    let photo = world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("not-placed.jpg", "red-8x6.jpg");

    let before = world.engine().scan().unwrap();
    assert_eq!(before.deliveries.len(), 1);
    let delivery = &before.deliveries[0];
    assert_eq!(delivery.customer, "Puskesmas Ubung");
    assert_eq!(delivery.delivery_date, date(2026, 12, 17));
    assert_eq!(delivery.pending_photos, std::slice::from_ref(&photo));
    assert!(delivery.uploaded_photos.is_empty());

    world.engine().upload_pass().unwrap();

    let after = world.engine().scan().unwrap();
    assert!(after.deliveries[0].pending_photos.is_empty());
    assert_eq!(after.deliveries[0].uploaded_photos, [photo]);
    assert_eq!(world.attachment_count(), 1, "scan uploads nothing");
}

// HEIC/HEIF Proof Photos. Each fixture stores a 64x48 blue picture with a red
// top-left quadrant; tests/fixtures/make-heic-fixtures.sh says how each one
// must look the right way up.

/// What Discord would show for an uploaded JPEG: its size and which corners are red.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    width: u32,
    height: u32,
    red_corners: Vec<&'static str>,
}

fn shown(name: &str, red_corner: Option<&'static str>) -> Shown {
    let (width, height) = if name == "landscape" {
        (64, 48)
    } else {
        (48, 64)
    };
    Shown {
        width,
        height,
        red_corners: red_corner.into_iter().collect(),
    }
}

/// Decodes an uploaded attachment, which must be a JPEG that carries no
/// orientation of its own (Discord would otherwise rotate it again).
fn shown_jpeg(bytes: &[u8]) -> Shown {
    use image::ImageDecoder;
    assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]), "not a JPEG");
    let mut decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(
        decoder.orientation().unwrap(),
        image::metadata::Orientation::NoTransforms
    );
    let image = image::DynamicImage::from_decoder(decoder)
        .unwrap()
        .to_rgb8();
    let (w, h) = image.dimensions();
    let red = |x: u32, y: u32| {
        let [r, g, b] = image.get_pixel(x, y).0;
        r > 200 && g < 60 && b < 60
    };
    let corners = [
        ("top-left", 4, 4),
        ("top-right", w - 5, 4),
        ("bottom-left", 4, h - 5),
        ("bottom-right", w - 5, h - 5),
    ];
    Shown {
        width: w,
        height: h,
        red_corners: corners
            .into_iter()
            .filter(|&(_, x, y)| red(x, y))
            .map(|(name, _, _)| name)
            .collect(),
    }
}

impl World {
    /// The single attachment posted in `title`'s Customer Post, as (file name, bytes).
    fn only_attachment(&self, title: &str) -> (String, Vec<u8>) {
        let mut attachments: Vec<_> = self
            .post(title)
            .messages
            .into_iter()
            .flat_map(|m| m.attachments)
            .collect();
        assert_eq!(attachments.len(), 1, "{attachments:?}");
        let attachment = attachments.remove(0);
        (attachment.file_name, attachment.bytes)
    }

    /// Every file in the Proof Folder, relative and sorted.
    fn proof_folder_files(&self) -> Vec<String> {
        let mut files = Vec::new();
        let mut stack = vec![self.proof_folder.path().to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let relative = path.strip_prefix(self.proof_folder.path()).unwrap();
                    files.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        files.sort();
        files
    }
}

#[test]
fn a_heic_photo_is_uploaded_as_a_jpeg_and_the_original_stays_untouched() {
    let world = World::new();
    let original = world.put(
        "Puskesmas Ubung/2026-12-17/IMG_0001.heic",
        "upright-64x48.heic",
    );

    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 1);
    assert!(report.photo_errors.is_empty(), "{:?}", report.photo_errors);
    let (file_name, bytes) = world.only_attachment("Puskesmas Ubung");
    assert_eq!(file_name, "IMG_0001.jpg");
    assert_eq!(shown_jpeg(&bytes), shown("landscape", Some("top-left")));
    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [("17 Desember 2026".to_owned(), names(&["IMG_0001.jpg"]))]
    );
    assert_eq!(
        fs::read(&original).unwrap(),
        fs::read(fixture_path("upright-64x48.heic")).unwrap(),
        "the original is never modified"
    );
    assert_eq!(
        world.proof_folder_files(),
        [
            "Puskesmas Ubung/.metadata",
            "Puskesmas Ubung/2026-12-17/IMG_0001.heic"
        ],
        "no converted file lands in the Proof Folder"
    );
}

#[test]
fn heic_and_heif_photos_are_recognised_in_any_case() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/a.heic", "upright-64x48.heic");
    world.put("Puskesmas Ubung/2026-12-17/b.HEIC", "irot-90cw-64x48.heic");
    world.put("Puskesmas Ubung/2026-12-17/c.heif", "exif6-64x48.heic");
    world.put(
        "Puskesmas Ubung/2026-12-17/d.Heif",
        "irot-and-exif6-64x48.heic",
    );

    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 4);
    assert_eq!(
        world.photo_messages("Puskesmas Ubung"),
        [(
            "17 Desember 2026".to_owned(),
            names(&["a.jpg", "b.jpg", "c.jpg", "d.jpg"])
        )]
    );
    for message in world.post("Puskesmas Ubung").messages.iter().skip(1) {
        for attachment in &message.attachments {
            shown_jpeg(&attachment.bytes);
        }
    }
}

#[test]
fn a_rotated_heic_arrives_upright() {
    for fixture in [
        "irot-90cw-64x48.heic",
        "exif6-64x48.heic",
        "irot-and-exif6-64x48.heic",
    ] {
        let world = World::new();
        world.put("Puskesmas Ubung/2026-12-17/IMG_0001.HEIC", fixture);

        world.engine().upload_pass().unwrap();

        let (file_name, bytes) = world.only_attachment("Puskesmas Ubung");
        assert_eq!(file_name, "IMG_0001.jpg", "{fixture}");
        assert_eq!(
            shown_jpeg(&bytes),
            shown("portrait", Some("top-right")),
            "{fixture}"
        );
    }
}

#[test]
fn an_uploaded_heic_is_not_converted_or_uploaded_again_after_a_restart() {
    let world = World::new();
    let photo = world.put(
        "Puskesmas Ubung/2026-12-17/IMG_0001.heic",
        "irot-90cw-64x48.heic",
    );
    world.put(
        "Puskesmas Ubung/2026-12-17/IMG_0001 (1).HEIC",
        "irot-90cw-64x48.heic",
    );
    world.engine().upload_pass().unwrap();

    let after_restart = world.engine().upload_pass().unwrap();

    assert_eq!(after_restart.uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
    let scan = world.engine().scan().unwrap();
    assert!(scan.deliveries[0].pending_photos.is_empty());
    assert_eq!(scan.deliveries[0].uploaded_photos.len(), 2);
    assert!(scan.deliveries[0].uploaded_photos.contains(&photo));
}

#[test]
fn a_heic_that_fails_to_decode_is_a_photo_error_and_the_pass_goes_on() {
    let world = World::new();
    let broken = world
        .proof_folder
        .path()
        .join("Apotek Sehat/2026-12-16/broken.heic");
    world.put_bytes("Apotek Sehat/2026-12-16/broken.heic", b"not really a HEIC");
    world.put("Apotek Sehat/2026-12-16/ok.jpg", "red-8x6.jpg");
    world.put_bytes(
        "Puskesmas Ubung/2026-12-17/only-broken.HEIF",
        b"\0\0\0\x18ftypheic",
    );
    world.put("RS Sanglah/2026-12-17/IMG_0001.heic", "upright-64x48.heic");

    let report = world.engine().upload_pass().unwrap();

    assert_eq!((report.uploaded_photos, report.deliveries), (2, 2));
    let mut failed: Vec<_> = report
        .photo_errors
        .iter()
        .map(|notice| {
            assert_eq!(notice.key, keys::ERROR_PHOTO_UNCONVERTIBLE);
            assert!(keys::ALL.contains(&notice.key));
            assert!(notice.get("detail").is_some(), "{notice}");
            notice.get("path").unwrap()
        })
        .collect();
    failed.sort();
    assert_eq!(failed.len(), 2);
    assert_eq!(failed[0], broken.display().to_string());
    assert!(failed[1].ends_with("only-broken.HEIF"), "{failed:?}");
    assert_eq!(report.notice().key, keys::UPLOAD_RESULT_WITH_FAILURES);
    assert_eq!(report.notice().get("photos").as_deref(), Some("2"));
    assert_eq!(report.notice().get("failed").as_deref(), Some("2"));
    assert_eq!(
        world.photo_messages("Apotek Sehat"),
        [("16 Desember 2026".to_owned(), names(&["ok.jpg"]))]
    );
    assert_eq!(world.photo_messages("RS Sanglah").len(), 1);
    assert!(
        world
            .forum
            .customer_posts_titled("Puskesmas Ubung")
            .is_empty(),
        "no Customer Post for a Delivery with nothing that could be uploaded"
    );

    let scan = world.engine().scan().unwrap();
    let apotek = &scan.deliveries[0];
    assert_eq!(
        apotek.pending_photos,
        [broken],
        "still Pending, to retry later"
    );

    let again = world.engine().upload_pass().unwrap();
    assert_eq!(again.uploaded_photos, 0);
    assert_eq!(again.photo_errors.len(), 2);
    assert_eq!(world.attachment_count(), 2);
}

/// Every attachment in Discord, by file name, to check nothing went up twice.
fn uploaded_file_names(world: &World) -> Vec<String> {
    let mut names: Vec<_> = world
        .forum
        .customer_posts()
        .into_iter()
        .flat_map(|p| p.messages)
        .flat_map(|m| m.attachments)
        .map(|a| a.file_name)
        .collect();
    names.sort();
    names
}

fn pending_count(world: &World) -> usize {
    world
        .engine()
        .scan()
        .unwrap()
        .deliveries
        .iter()
        .map(|d| d.pending_photos.len())
        .sum()
}

#[test]
fn a_pass_failing_midway_keeps_unconfirmed_photos_pending_for_the_next_pass() {
    let world = World::new();
    world.put("Apotek Sehat/2026-12-16/a.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-16/b.jpg", "blue-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/c.png", "green-6x8.png");
    world
        .forum
        .fail_after(4, ProofForumError::Unavailable("connection reset".into()));

    let error = world.engine().upload_pass().unwrap_err();

    assert_eq!(error.notice().key, keys::ERROR_DISCORD_UNAVAILABLE);
    assert!(!error.needs_staff(), "a later pass may simply succeed");
    assert_eq!(uploaded_file_names(&world), ["a.jpg"]);
    assert_eq!(pending_count(&world), 2);

    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 2);
    assert_eq!(uploaded_file_names(&world), ["a.jpg", "b.jpg", "c.png"]);
    assert_eq!(pending_count(&world), 0);
    assert_eq!(world.forum.customer_posts().len(), 2, "no duplicate posts");
}

#[test]
fn a_large_delivery_failing_after_its_first_message_keeps_the_rest_pending() {
    let world = World::new();
    for i in 0..12 {
        world.put_bytes(
            &format!("Puskesmas Ubung/2026-12-17/IMG_{i:04}.jpg"),
            format!("photo {i}").as_bytes(),
        );
    }
    world
        .forum
        .fail_after(3, ProofForumError::Unavailable("HTTP 503".into()));

    world.engine().upload_pass().unwrap_err();
    assert_eq!(world.attachment_count(), 10);
    assert_eq!(pending_count(&world), 2);

    world.engine().upload_pass().unwrap();
    assert_eq!(world.attachment_count(), 12);
    assert_eq!(pending_count(&world), 0);
}

#[test]
fn errors_staff_must_fix_stop_the_pass_midway_and_leave_the_rest_pending() {
    for (failure, key) in [
        (ProofForumError::Unauthorized, keys::ERROR_UNAUTHORIZED),
        (
            ProofForumError::MissingPermission,
            keys::ERROR_MISSING_PERMISSION,
        ),
        (ProofForumError::NotFound, keys::ERROR_PROOF_FORUM_NOT_FOUND),
    ] {
        let world = World::new();
        world.put("Puskesmas Ubung/2026-12-16/a.jpg", "red-8x6.jpg");
        world.put("Puskesmas Ubung/2026-12-17/b.jpg", "blue-8x6.jpg");
        world.put("Puskesmas Ubung/2026-12-18/c.jpg", "green-6x8.png");
        world.forum.fail_after(3, failure.clone());

        let error = world.engine().upload_pass().unwrap_err();

        assert_eq!(error.notice().key, key, "{failure:?}");
        assert!(error.needs_staff(), "{failure:?}");
        assert_eq!(uploaded_file_names(&world), ["a.jpg"], "{failure:?}");
        assert_eq!(pending_count(&world), 2, "c.jpg was never tried");

        world.engine().upload_pass().unwrap();
        assert_eq!(uploaded_file_names(&world), ["a.jpg", "b.jpg", "c.jpg"]);
    }
}

#[test]
fn scan_links_only_uploaded_deliveries_to_their_customer_post() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/a.jpg", "red-8x6.jpg");

    let before = world.engine().scan().unwrap();
    assert_eq!(before.deliveries[0].customer_post_url, None);

    world.engine().upload_pass().unwrap();
    world.put("Puskesmas Ubung/2026-12-18/b.jpg", "blue-8x6.jpg");

    let after = world.engine().scan().unwrap();
    let post = world.post("Puskesmas Ubung");
    let url = world.forum.customer_post_url(&post.id);
    assert!(url.contains(&post.id.0), "{url}");
    assert_eq!(after.deliveries[0].delivery_date, date(2026, 12, 17));
    assert_eq!(after.deliveries[0].customer_post_url, Some(url));
    assert_eq!(after.deliveries[1].delivery_date, date(2026, 12, 18));
    assert_eq!(after.deliveries[1].customer_post_url, None);
}

#[test]
fn a_failed_pass_names_the_delivery_it_stopped_at() {
    let world = World::new();
    world.put("Apotek Sehat/2026-12-17/a.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Puskesmas Ubung/2026-12-01/b.jpg", "blue-8x6.jpg");
    world
        .forum
        .fail_next_post_message(ProofForumError::Unavailable("connection reset".into()));

    let error = world.engine().upload_pass().unwrap_err();

    assert_eq!(error.notice().key, keys::ERROR_DISCORD_UNAVAILABLE);
    assert_eq!(
        error.delivery(),
        Some(&DeliveryKey {
            customer: "Puskesmas Ubung".into(),
            delivery_date: date(2026, 12, 1),
        })
    );
}

#[test]
fn a_failure_outside_any_delivery_names_none() {
    let world = World::new();
    let engine = UploadEngine::new(
        world.proof_folder.path().join("missing"),
        world.forum.clone(),
        world.ledger_path(),
        Arc::new(FixedClock(date(2026, 12, 18))),
    );

    assert_eq!(engine.upload_pass().unwrap_err().delivery(), None);
}

#[test]
fn a_delivery_over_the_message_size_limit_is_split_into_messages_with_the_same_label() {
    let world = World::new();
    world.forum.set_upload_limits(UploadLimits {
        max_attachments: 10,
        max_bytes: 1000,
    });
    for n in 1..=3u8 {
        world.put_bytes(
            &format!("Puskesmas Ubung/2026-12-17/IMG_000{n}.jpg"),
            &[n; 400],
        );
    }

    world.engine().upload_pass().unwrap();

    let messages = world.photo_messages("Puskesmas Ubung");
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(
        messages
            .iter()
            .all(|(label, _)| label == "17 Desember 2026")
    );
    assert_eq!(
        messages.iter().map(|(_, names)| names.len()).sum::<usize>(),
        3
    );
    assert!(messages.iter().all(|(_, names)| names.len() <= 2));
}

#[test]
fn an_oversized_photo_is_downscaled_to_fit_and_the_original_is_untouched() {
    let world = World::new();
    let limit = 150_000;
    world.forum.set_upload_limits(UploadLimits {
        max_attachments: 10,
        max_bytes: limit,
    });
    let original = noisy_jpeg(1200, 900);
    assert!(original.len() as u64 > limit, "fixture must be oversized");
    world.put_bytes("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", &original);

    world.engine().upload_pass().unwrap();

    let post = world.post("Puskesmas Ubung");
    let attachment = &post.messages[1].attachments[0];
    assert!(attachment.bytes.len() as u64 <= limit);
    assert_eq!(attachment.file_name, "IMG_0001.jpg");
    assert_eq!(
        image::guess_format(&attachment.bytes).unwrap(),
        image::ImageFormat::Jpeg
    );
    image::load_from_memory(&attachment.bytes).unwrap();
    assert_eq!(
        fs::read(
            world
                .proof_folder
                .path()
                .join("Puskesmas Ubung/2026-12-17/IMG_0001.jpg")
        )
        .unwrap(),
        original
    );
}

#[test]
fn renaming_an_uploaded_photo_does_not_upload_it_again() {
    let world = World::new();
    let photo = world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();

    fs::rename(&photo, photo.with_file_name("renamed.jpg")).unwrap();
    let report = world.engine().upload_pass().unwrap();

    assert_eq!(report.uploaded_photos, 0);
    assert_eq!(world.attachment_count(), 1);
    assert_eq!(world.photo_messages("Puskesmas Ubung").len(), 1);
}

/// A JPEG of pseudo-random noise: big for its dimensions.
fn noisy_jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let image = image::RgbImage::from_fn(width, height, |_, _| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        image::Rgb([state as u8, (state >> 8) as u8, (state >> 16) as u8])
    });
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    bytes
}

#[test]
fn supplier_pass_scans_supplier_date_folders_into_one_supplier_post_per_supplier() {
    let world = World::new();
    world.put_supplier("CV Maju Jaya/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put_supplier("CV Maju Jaya/2026-12-17/IMG_0002.png", "green-6x8.png");
    world.put_supplier("CV Maju Jaya/2026-12-10/IMG_0003.jpg", "blue-8x6.jpg");
    world.put_supplier("PT Sinar/2026-12-17/IMG_0004.jpg", "red-8x6.jpg");
    world.put_supplier("loose.jpg", "red-8x6.jpg");

    let scan = world.supplier_engine().scan().unwrap();
    assert_eq!(scan.deliveries.len(), 3);
    assert_eq!(scan.unplaced_photos.len(), 1);

    let report = world.supplier_engine().upload_pass().unwrap();
    assert_eq!(report.uploaded_photos, 4);

    assert!(
        world.forum.customer_posts().is_empty(),
        "nothing lands in the Customer forum"
    );
    let posts = world.forum.supplier_posts();
    assert_eq!(posts.len(), 2);
    let maju = world.forum.supplier_posts_titled("CV Maju Jaya");
    assert_eq!(maju.len(), 1);
    let mut labels: Vec<_> = maju[0]
        .messages
        .iter()
        .skip(1)
        .map(|m| m.label.clone())
        .collect();
    labels.sort();
    assert_eq!(labels, ["10 Desember 2026", "17 Desember 2026"]);
    assert_eq!(world.forum.supplier_posts_titled("PT Sinar").len(), 1);

    let again = world.supplier_engine().upload_pass().unwrap();
    assert_eq!(again.uploaded_photos, 0);
    assert_eq!(world.forum.supplier_posts().len(), 2);
}

#[test]
fn a_matching_customer_upload_is_not_repeated_in_the_supplier_archive_or_vice_versa() {
    let world = World::new();
    world.put("Toko Abadi/2026-12-17/a.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    assert_eq!(world.attachment_count(), 1);

    world.put_supplier("Toko Abadi/2026-12-17/a.jpg", "red-8x6.jpg");
    let report = world.supplier_engine().upload_pass().unwrap();
    assert_eq!(report.uploaded_photos, 1, "Supplier history is independent");

    // The Customer archive was not touched again.
    assert_eq!(world.post("Toko Abadi").messages.len(), 2);
    let supplier = world.forum.supplier_posts_titled("Toko Abadi");
    assert_eq!(supplier.len(), 1);
    assert_eq!(supplier[0].messages.len(), 2);

    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(
        world
            .supplier_engine()
            .upload_pass()
            .unwrap()
            .uploaded_photos,
        0
    );
}
