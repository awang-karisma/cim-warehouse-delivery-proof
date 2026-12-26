//! Verify and free space through the upload engine's public interface: a
//! temporary Proof Folder, the in-memory Proof Forum fake (where a test can
//! "lose" a message the way a Discord moderator could), a temporary upload
//! ledger and a fixed clock.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::civil::date;
use tempfile::TempDir;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::notice::keys;
use warehouse_delivery_proof::proof_forum::ProofForumError;
use warehouse_delivery_proof::proof_forum::fake::{FakeCustomerPost, FakeProofForum};
use warehouse_delivery_proof::upload_engine::{
    DeliveryKey, FreeSpacePreview, KeptPhoto, KeptReason, UploadEngine, VerifyReport,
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

    fn path(&self, relative: &str) -> PathBuf {
        self.proof_folder.path().join(relative)
    }

    fn put(&self, relative: &str, fixture: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixture_path(fixture), &path).unwrap();
        path
    }

    fn post(&self, title: &str) -> FakeCustomerPost {
        let mut posts = self.forum.customer_posts_titled(title);
        assert_eq!(posts.len(), 1, "Customer Posts titled {title:?}: {posts:?}");
        posts.remove(0)
    }

    /// Deletes, in the fake Discord, the message holding attachment `file_name`.
    fn lose_message_with(&self, title: &str, file_name: &str) {
        let post = self.post(title);
        let message = post
            .messages
            .iter()
            .find(|m| m.attachments.iter().any(|a| a.file_name == file_name))
            .expect("a message with that attachment");
        self.forum.delete_message(&post.id, &message.id);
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

fn delivery(customer: &str, day: i8) -> DeliveryKey {
    DeliveryKey {
        customer: customer.into(),
        delivery_date: date(2026, 12, day),
    }
}

fn file_size(fixture: &str) -> u64 {
    fs::metadata(fixture_path(fixture)).unwrap().len()
}

#[test]
fn free_space_deletes_verified_photos_and_the_empty_delivery_folder() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();

    let report = world
        .engine()
        .free_space(&delivery("Puskesmas Ubung", 17))
        .unwrap();

    assert_eq!(report.deleted_photos, 2);
    assert_eq!(
        report.freed_bytes,
        file_size("red-8x6.jpg") + file_size("blue-8x6.jpg")
    );
    assert!(report.kept.is_empty());
    assert!(report.delivery_folder_removed);
    assert!(!world.path("Puskesmas Ubung/2026-12-17").exists());
}

#[test]
fn the_customer_folder_and_its_identity_marker_stay_for_the_next_delivery() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let report = world
        .engine()
        .free_space(&delivery("Puskesmas Ubung", 17))
        .unwrap();

    assert!(report.delivery_folder_removed);
    assert!(world.path("Puskesmas Ubung").is_dir());
    assert!(world.path("Puskesmas Ubung/.metadata").is_file());
    world.put("Puskesmas Ubung/2026-12-18/IMG_0002.jpg", "blue-8x6.jpg");
    let scan = world.engine().scan().unwrap();
    assert!(
        scan.identity_warnings.is_empty(),
        "{:?}",
        scan.identity_warnings
    );
    world.engine().upload_pass().unwrap();
    assert_eq!(
        world.forum.customer_posts_titled("Puskesmas Ubung").len(),
        1
    );
    assert_eq!(world.attachment_count(), 2);
}

#[test]
fn the_delivery_folder_stays_while_it_holds_other_files() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    fs::write(
        world.path("Puskesmas Ubung/2026-12-17/notes.txt"),
        "keep me",
    )
    .unwrap();
    fs::write(world.path("Puskesmas Ubung/2026-12-17/.hidden"), "keep me").unwrap();

    let report = world
        .engine()
        .free_space(&delivery("Puskesmas Ubung", 17))
        .unwrap();

    assert_eq!(report.deleted_photos, 1);
    assert!(!report.delivery_folder_removed);
    assert!(world.path("Puskesmas Ubung/2026-12-17/notes.txt").is_file());
    assert!(world.path("Puskesmas Ubung/2026-12-17/.hidden").is_file());
}

#[test]
fn a_lost_message_keeps_its_photo_and_makes_it_pending_again() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Puskesmas Ubung/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.lose_message_with("Puskesmas Ubung", "IMG_0001.jpg");

    let report = world
        .engine()
        .free_space(&delivery("Puskesmas Ubung", 17))
        .unwrap();

    assert_eq!(report.deleted_photos, 1);
    assert_eq!(report.freed_bytes, file_size("blue-8x6.jpg"));
    assert_eq!(
        report.kept,
        [KeptPhoto {
            path: world.path("Puskesmas Ubung/2026-12-17/IMG_0001.jpg"),
            reason: KeptReason::MissingInDiscord,
        }]
    );
    assert!(!report.delivery_folder_removed);
    assert!(
        world
            .path("Puskesmas Ubung/2026-12-17/IMG_0001.jpg")
            .is_file()
    );
    assert!(
        !world
            .path("Puskesmas Ubung/2026-12-17/IMG_0002.jpg")
            .exists()
    );

    let scan = world.engine().scan().unwrap();
    assert_eq!(scan.deliveries[0].pending_photos.len(), 1);
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 1);
    assert_eq!(world.attachment_count(), 2);
}

#[test]
fn a_message_that_lost_the_photos_attachment_counts_as_missing() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    // The message is still there, edited to drop its attachment.
    let post = world.post("Customer");
    let message = post.messages.last().unwrap().clone();
    world.forum.remove_attachments(&post.id, &message.id);

    let report = world.engine().verify(&delivery("Customer", 17)).unwrap();

    assert_eq!(report.missing, 1);
    assert_eq!(report.verified, 0);
}

#[test]
fn pending_photos_are_kept_and_reported() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");

    let report = world
        .engine()
        .free_space(&delivery("Customer", 17))
        .unwrap();

    assert_eq!(report.deleted_photos, 0);
    assert_eq!(report.kept[0].reason, KeptReason::Pending);
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
    assert_eq!(world.attachment_count(), 0, "free space never uploads");
}

#[test]
fn a_discord_error_stops_free_space_before_anything_is_deleted() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Customer/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("down".into()));

    let error = world
        .engine()
        .free_space(&delivery("Customer", 17))
        .unwrap_err();

    assert_eq!(error.notice().key, keys::ERROR_DISCORD_UNAVAILABLE);
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
    assert!(world.path("Customer/2026-12-17/IMG_0002.jpg").is_file());
    let scan = world.engine().scan().unwrap();
    assert!(
        scan.deliveries[0].pending_photos.is_empty(),
        "nothing demoted"
    );
}

#[test]
fn free_space_never_touches_other_deliveries_or_unplaced_photos() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Customer/2026-12-16/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Customer/2026-12-17/nested/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Customer/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();

    world
        .engine()
        .free_space(&delivery("Customer", 17))
        .unwrap();

    assert!(!world.path("Customer/2026-12-17/IMG_0001.jpg").exists());
    assert!(world.path("Customer/2026-12-16/IMG_0001.jpg").is_file());
    assert!(
        world
            .path("Customer/2026-12-17/nested/IMG_0001.jpg")
            .is_file()
    );
    assert!(world.path("Customer/IMG_0001.jpg").is_file());
}

#[test]
fn the_preview_states_how_many_photos_and_how_much_space_without_asking_discord() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Customer/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Customer/2026-12-17/IMG_0003.png", "green-6x8.png");
    world
        .forum
        .fail_next_call(ProofForumError::Unavailable("down".into()));

    let preview = world
        .engine()
        .free_space_preview(&delivery("Customer", 17))
        .unwrap();

    assert_eq!(
        preview,
        FreeSpacePreview {
            photos: 2,
            bytes: file_size("red-8x6.jpg") + file_size("blue-8x6.jpg"),
        }
    );
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
}

#[test]
fn verify_turns_photos_missing_in_discord_back_into_pending_photos() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.put("Customer/2026-12-17/IMG_0002.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();
    world.lose_message_with("Customer", "IMG_0002.jpg");

    let report = world.engine().verify(&delivery("Customer", 17)).unwrap();

    assert_eq!(
        report,
        VerifyReport {
            verified: 1,
            missing: 1,
            unverifiable: 0
        }
    );
    let scan = world.engine().scan().unwrap();
    assert_eq!(
        scan.deliveries[0].pending_photos,
        [world.path("Customer/2026-12-17/IMG_0002.jpg")]
    );
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
    assert!(world.path("Customer/2026-12-17/IMG_0002.jpg").is_file());
    assert_eq!(world.engine().upload_pass().unwrap().uploaded_photos, 1);
    let again = world.engine().verify(&delivery("Customer", 17)).unwrap();
    assert_eq!(again.verified, 2);
    assert_eq!(again.missing, 0);
}

#[test]
fn deleting_local_files_outside_the_app_changes_nothing_in_discord() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.put("Other/2026-12-17/IMG_0001.jpg", "blue-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let before = world.forum.customer_posts();

    fs::remove_file(world.path("Customer/2026-12-17/IMG_0001.jpg")).unwrap();
    fs::remove_dir_all(world.path("Other")).unwrap();
    let engine = world.engine();
    engine.scan().ok();
    engine.upload_pass().ok();
    engine.verify(&delivery("Customer", 17)).unwrap();
    engine.free_space(&delivery("Customer", 17)).unwrap();

    assert_eq!(world.forum.customer_posts(), before);
}

#[test]
fn a_delivery_that_left_the_proof_folder_is_a_message_key() {
    let world = World::new();
    let error = world
        .engine()
        .free_space(&delivery("Customer", 17))
        .unwrap_err();
    assert_eq!(error.notice().key, keys::ERROR_DELIVERY_GONE);
}

#[test]
fn a_customer_needing_identity_attention_is_neither_verified_nor_freed() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    fs::remove_file(world.path("Customer/.metadata")).unwrap();

    assert!(world.engine().verify(&delivery("Customer", 17)).is_err());
    assert!(
        world
            .engine()
            .free_space(&delivery("Customer", 17))
            .is_err()
    );
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
}

#[test]
fn supplier_receipts_verify_and_free_space_in_their_own_archive() {
    let world = World::new();
    // The same photo, as a Customer Delivery and as a Supplier Receipt.
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let supplier = World {
        proof_folder: TempDir::new().unwrap(),
        data_folder: TempDir::new().unwrap(),
        forum: world.forum.clone(),
    };
    let supplier_engine = UploadEngine::new_supplier(
        supplier.proof_folder.path(),
        world.forum.clone(),
        world.ledger_path(),
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    supplier.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    // Not uploaded as a Supplier Receipt yet: the Customer upload doesn't count.
    let report = supplier_engine
        .free_space(&delivery("Customer", 17))
        .unwrap();
    assert_eq!(report.kept[0].reason, KeptReason::Pending);

    supplier_engine.upload_pass().unwrap();
    let report = supplier_engine
        .free_space(&delivery("Customer", 17))
        .unwrap();
    assert_eq!(report.deleted_photos, 1);
    assert!(
        supplier.path("Customer").is_dir(),
        "a Supplier folder is never removed"
    );
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
}

#[test]
fn a_photo_changed_after_upload_is_not_deleted() {
    let world = World::new();
    world.put("Customer/2026-12-17/IMG_0001.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    // Replaced with different content under the same name: it is a new,
    // Pending Photo, never the uploaded one.
    world.put("Customer/2026-12-17/IMG_0001.jpg", "blue-8x6.jpg");

    let report = world
        .engine()
        .free_space(&delivery("Customer", 17))
        .unwrap();

    assert_eq!(report.deleted_photos, 0);
    assert_eq!(report.kept[0].reason, KeptReason::Pending);
    assert!(world.path("Customer/2026-12-17/IMG_0001.jpg").is_file());
}
