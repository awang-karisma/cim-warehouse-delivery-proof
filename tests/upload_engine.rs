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
use warehouse_delivery_proof::proof_forum::{ProofForum, ProofForumError};
use warehouse_delivery_proof::upload_engine::UploadEngine;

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
        self.data_folder.path().join("upload-ledger.json")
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
    assert_eq!(files, std::slice::from_ref(&photo));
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
