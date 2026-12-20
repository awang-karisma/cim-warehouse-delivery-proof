use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use warehouse_delivery_proof::{photo_organizer, settings::Settings};

fn fixture() -> (TempDir, Settings) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    fs::write(
        &path,
        serde_json::json!({
            "proof_folder": temp.path().join("proof"),
            "server_id": "1",
            "proof_forum_id": "2",
            "photo_intake": {
                "intake_folder": temp.path().join("intake"),
                "duplicates_folder": temp.path().join("intake/phone/duplicates"),
                "holding_folder": temp.path().join("intake/holding")
            }
        })
        .to_string(),
    )
    .unwrap();
    (temp, Settings::load(&path).unwrap())
}

fn file(root: &Path, relative: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"unchanged").unwrap();
}

#[test]
fn lists_only_active_proof_photos_from_saved_folders() {
    let (temp, settings) = fixture();
    let path = temp.path().join("saved.json");
    settings.save(&path).unwrap();
    let settings = Settings::load(&path).unwrap();
    let intake = temp.path().join("intake");
    let expected = [
        "a.JPG",
        "phone/DCIM/b.jPeG",
        "phone/c.PnG",
        "phone/d.heIC",
        "z.HEIF",
    ];
    for name in expected.into_iter().chain([
        ".hidden.jpg",
        ".cache/hidden.png",
        "Review/2026-01-01-01/grouped.jpg",
        "phone/duplicates/nested/copied.jpg",
        "holding/later.heic",
        "movie.mp4",
        "document.pdf",
        "Thumbs.db",
        ".DS_Store",
        "desktop.ini",
    ]) {
        file(&intake, name);
    }
    file(temp.path(), "proof/Customer/2026-01-01/uploaded.jpg");

    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.photos, expected.map(PathBuf::from));
    assert_eq!(fs::read(intake.join("a.JPG")).unwrap(), b"unchanged");
    assert!(intake.join("phone/duplicates/nested/copied.jpg").is_file());
}

#[cfg(unix)]
#[test]
fn does_not_follow_links_outside_intake_or_into_a_cycle() {
    use std::os::unix::fs::symlink;

    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "active.jpg");
    file(temp.path(), "elsewhere/outside.jpg");
    symlink(&intake, intake.join("loop")).unwrap();
    symlink(temp.path().join("elsewhere"), intake.join("linked-dir")).unwrap();
    symlink(
        temp.path().join("elsewhere/outside.jpg"),
        intake.join("linked-file.jpg"),
    )
    .unwrap();

    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.photos, [PathBuf::from("active.jpg")]);
}

#[test]
fn refuses_to_scan_a_proof_or_output_folder_as_intake() {
    let (temp, mut settings) = fixture();
    file(temp.path(), "proof/archived.jpg");
    for path in [temp.path().join("proof"), temp.path().to_path_buf()] {
        settings.photo_intake.intake_folder = Some(path);
        assert!(photo_organizer::scan_intake(&settings).is_err());
    }

    let intake = temp.path().join("intake");
    file(&intake, "active.jpg");
    settings.photo_intake.intake_folder = Some(intake.clone());
    settings.photo_intake.holding_folder = Some(intake);
    assert!(photo_organizer::scan_intake(&settings).is_err());
}

#[test]
fn settings_reject_intake_inside_proof_and_holding_inside_intake() {
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    let holding = intake.join("holding");
    let delivery = temp.path().join("proof/Customer/2026-01-01");
    fs::create_dir_all(&holding).unwrap();
    fs::create_dir_all(&delivery).unwrap();

    assert_eq!(
        photo_organizer::validate_folders(&settings)
            .unwrap_err()
            .key,
        "intake-holding-overlap",
    );
    settings.photo_intake.holding_folder = None;
    assert!(photo_organizer::validate_folders(&settings).is_ok());

    settings.photo_intake.intake_folder = Some(delivery);
    assert_eq!(
        photo_organizer::validate_folders(&settings)
            .unwrap_err()
            .key,
        "intake-folder-overlap",
    );
}

#[cfg(unix)]
#[test]
fn excludes_managed_output_configured_via_an_alias() {
    use std::os::unix::fs::symlink;

    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "active.jpg");
    file(&intake, "processed/copy.jpg");
    let alias = temp.path().join("duplicates-alias");
    symlink(intake.join("processed"), &alias).unwrap();
    settings.photo_intake.duplicates_folder = Some(alias);

    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.photos, [PathBuf::from("active.jpg")]);
}
