//! What automatic uploads need from an upload pass: it skips photos that
//! haven't settled yet and reports progress as it goes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::civil::date;
use tempfile::TempDir;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;
use warehouse_delivery_proof::upload_engine::{
    DeliveryKey, PassObserver, UploadEngine, UploadProgress,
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

    fn engine(&self) -> UploadEngine {
        UploadEngine::new(
            self.proof_folder.path(),
            self.forum.clone(),
            self.data_folder
                .path()
                .join("warehouse-delivery-proof.sqlite3"),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    }

    fn put(&self, relative: &str, fixture: &str) -> PathBuf {
        let path = self.proof_folder.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(fixture),
            &path,
        )
        .unwrap();
        path
    }

    fn uploaded_file_names(&self) -> Vec<String> {
        let mut names: Vec<_> = self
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
}

#[derive(Default)]
struct Recorder {
    unsettled: Vec<PathBuf>,
    progress: Vec<UploadProgress>,
}

impl PassObserver for Recorder {
    fn is_settled(&mut self, photo: &Path) -> bool {
        !self.unsettled.iter().any(|p| p == photo)
    }

    fn progress(&mut self, progress: &UploadProgress) {
        self.progress.push(progress.clone());
    }
}

#[test]
fn a_photo_not_yet_settled_is_left_pending_for_a_later_pass() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/done.jpg", "red-8x6.jpg");
    let copying = world.put("Puskesmas Ubung/2026-12-17/copying.jpg", "blue-8x6.jpg");
    let mut observer = Recorder {
        unsettled: vec![copying],
        ..Recorder::default()
    };

    let report = world.engine().upload_pass_observed(&mut observer).unwrap();

    assert_eq!(report.uploaded_photos, 1);
    assert_eq!(world.uploaded_file_names(), ["done.jpg"]);
    let scan = world.engine().scan().unwrap();
    assert_eq!(scan.deliveries[0].pending_photos.len(), 1);

    world
        .engine()
        .upload_pass_observed(&mut Recorder::default())
        .unwrap();
    assert_eq!(world.uploaded_file_names(), ["copying.jpg", "done.jpg"]);
}

#[test]
fn a_pass_reports_photos_done_of_total_and_the_delivery_it_is_uploading() {
    let world = World::new();
    world.put("Apotek Sehat/2026-12-16/a.jpg", "red-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/b.jpg", "blue-8x6.jpg");
    world.put("Puskesmas Ubung/2026-12-17/c.jpg", "red-8x6.jpg");
    let mut observer = Recorder::default();

    world.engine().upload_pass_observed(&mut observer).unwrap();

    let apotek = Some(DeliveryKey {
        customer: "Apotek Sehat".into(),
        delivery_date: date(2026, 12, 16),
    });
    let ubung = Some(DeliveryKey {
        customer: "Puskesmas Ubung".into(),
        delivery_date: date(2026, 12, 17),
    });
    let progress = |done, delivery: &Option<DeliveryKey>| UploadProgress {
        done,
        total: 3,
        delivery: delivery.clone(),
    };
    assert_eq!(
        observer.progress,
        [
            progress(0, &apotek),
            progress(1, &apotek),
            progress(1, &ubung),
            progress(3, &ubung),
        ]
    );
}

#[test]
fn a_pass_with_nothing_pending_reports_no_progress() {
    let world = World::new();
    world.put("Puskesmas Ubung/2026-12-17/a.jpg", "red-8x6.jpg");
    world.engine().upload_pass().unwrap();
    let mut observer = Recorder::default();

    world.engine().upload_pass_observed(&mut observer).unwrap();

    assert_eq!(observer.progress, []);
}
