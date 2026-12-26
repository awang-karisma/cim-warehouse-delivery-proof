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
fn date_only_photo_requires_explicit_date_review_before_confirmation() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101.jpg");
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let mut session = photo_organizer::OrganizationSession::new(review, vec!["Customer".into()]);
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .is_err()
    );
    assert!(temp.path().join("intake/20260101.jpg").exists());
    session
        .confirm_date(0, jiff::civil::date(2026, 1, 1))
        .unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
}

#[test]
fn conflict_requires_review_and_acknowledgement_survives_resume() {
    use warehouse_delivery_proof::{
        proof_forum::fake::FakeProofForum, upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    fs::create_dir_all(&intake).unwrap();
    fs::write(
        intake.join("20260102_100000.png"),
        include_bytes!("fixtures/organizer-exif.png"),
    )
    .unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let forum = FakeProofForum::new();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    session
        .confirm_date(0, jiff::civil::date(2026, 1, 1))
        .unwrap();
    session.save_draft(&settings, &ledger).unwrap();
    let mut resumed = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert!(
        resumed
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .is_empty()
    );
    assert!(
        settings
            .proof_folder
            .join("Customer/2026-01-01/20260102_100000.png")
            .exists()
    );
}

#[test]
fn new_similar_post_requires_fresh_explicit_decision() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = FakeProofForum::new();
    forum.create_customer_post("Customer A", "proof").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.refresh_catalog(&settings, &forum).unwrap();
    assert!(session.create_customer(0, "Customer A").is_err());
    session.create_customer(0, "customer  a").unwrap();
    forum.create_customer_post("CUSTOMER A", "proof").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    session.create_customer(0, "customer  a").unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .is_empty()
    );
}

#[test]
fn one_post_cannot_be_assigned_to_two_provisional_customer_names() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    fs::write(temp.path().join("intake/20260101_120000.jpg"), b"second").unwrap();
    let forum = FakeProofForum::new();
    let post = forum.create_customer_post("Customer A", "proof").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.refresh_catalog(&settings, &forum).unwrap();
    session.create_customer(0, "Customer  A").unwrap();
    session.create_customer(1, "Customer   A").unwrap();
    session.link_post(0, &post.id).unwrap();
    session.link_post(1, &post.id).unwrap();
    let ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let review = session.final_review(&ledger).unwrap();
    assert!(
        review
            .blockers
            .iter()
            .any(|blocker| blocker == "Customer Post is assigned to multiple Customers")
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    assert!(temp.path().join("intake/20260101_120000.jpg").exists());
}

#[test]
fn retry_survives_first_upload_linking_a_new_customer() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = FakeProofForum::new();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.refresh_catalog(&settings, &forum).unwrap();
    session.create_customer(0, "Customer").unwrap();
    let destination = settings
        .proof_folder
        .join("Customer/2026-01-01/20260101_100000.jpg");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::write(&destination, b"different").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .len(),
        1
    );
    let post = forum.create_customer_post("Customer", "Customer").unwrap();
    ledger.record_customer_post("Customer", &post.id).unwrap();
    fs::remove_file(&destination).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .is_empty()
    );
    assert_eq!(fs::read(destination).unwrap(), b"unchanged");
}

#[test]
fn a_post_already_linked_to_another_customer_cannot_be_reassigned() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = FakeProofForum::new();
    let post = forum.create_customer_post("Customer", "proof").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.refresh_catalog(&settings, &forum).unwrap();
    session.link_post(0, &post.id).unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    ledger.record_customer_post("Other", &post.id).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    assert_eq!(ledger.customer_post("Other").unwrap(), Some(post.id));
}

#[test]
fn organizer_preserves_an_explicitly_kept_discord_name_after_folder_rename() {
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock, proof_forum::fake::FakeProofForum, upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&settings.proof_folder, "Old/2026-01-01/old.jpg");
    let forum = Arc::new(FakeProofForum::new());
    let db = temp.path().join("ledger.sqlite3");
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db,
        Arc::new(FixedClock(jiff::civil::date(2026, 12, 18))),
    );
    engine.upload_pass().unwrap();
    fs::rename(
        settings.proof_folder.join("Old"),
        settings.proof_folder.join("New"),
    )
    .unwrap();
    engine.scan().unwrap();
    engine.decide_customer_rename("New", false).unwrap();
    file(&temp.path().join("intake"), "20260102_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["New".into()],
    );
    session.select_customer(0, "New").unwrap();
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, forum.as_ref())
            .unwrap()
            .failures
            .is_empty()
    );
    assert_eq!(forum.customer_posts()[0].title, "Old");
    assert!(
        settings
            .proof_folder
            .join("New/2026-01-02/20260102_100000.jpg")
            .exists()
    );
}

#[test]
fn customer_catalog_includes_remote_posts_and_requires_an_explicit_identity() {
    use warehouse_delivery_proof::proof_forum::{ProofForum, fake::FakeProofForum};
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = FakeProofForum::new();
    let post = forum
        .create_customer_post("Puskesmas Ubung", "proof")
        .unwrap();
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let mut session = photo_organizer::OrganizationSession::new(review, vec![]);
    session.refresh_catalog(&settings, &forum).unwrap();
    assert_eq!(
        session.similar_customers("puskesmas  ubung"),
        ["Puskesmas Ubung"]
    );
    session.link_post(0, &post.id).unwrap();
    assert_eq!(
        session.groups[0].customer.as_deref(),
        Some("Puskesmas Ubung")
    );
}

#[test]
fn duplicate_titles_require_choice_and_use_the_chosen_post_id() {
    use jiff::civil::date;
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = Arc::new(FakeProofForum::new());
    forum.create_customer_post("Customer", "first").unwrap();
    let chosen = forum.create_customer_post("Customer", "second").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.refresh_catalog(&settings, forum.as_ref()).unwrap();
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, forum.as_ref())
            .is_err()
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    session.link_post(0, &chosen.id).unwrap();
    session.save_draft(&settings, &ledger).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    let result = session
        .confirm_with_forum(&settings, &mut ledger, forum.as_ref())
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(
        ledger.customer_post("Customer").unwrap(),
        Some(chosen.id.clone())
    );
    drop(ledger);
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        temp.path().join("ledger.sqlite3"),
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
    let posts = forum.customer_posts();
    assert_eq!(posts[0].messages.len(), 1);
    assert_eq!(posts[1].id, chosen.id);
    assert_eq!(posts[1].messages.len(), 2);
}

#[test]
fn final_review_reports_photo_warnings_and_hold_choices() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101.jpg");
    fs::write(temp.path().join("intake/unknown.jpg"), b"another photo").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.hold_group(1).unwrap();
    let ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let review = session.final_review(&ledger).unwrap();
    assert_eq!(review.groups[0].customer, Some("Customer"));
    assert_eq!(review.held.len(), 1);
    assert!(!review.blockers.is_empty());
    session
        .confirm_date(0, jiff::civil::date(2026, 1, 1))
        .unwrap();
    assert!(session.final_review(&ledger).unwrap().blockers.is_empty());
}

#[test]
fn older_draft_is_preserved_but_requires_explicit_customer_reconfirmation() {
    use warehouse_delivery_proof::{
        proof_forum::fake::FakeProofForum, upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let mut old = serde_json::to_value(session).unwrap();
    let object = old.as_object_mut().unwrap();
    for key in [
        "reviewed_dates",
        "catalog_posts",
        "selected_posts",
        "approved_posts",
        "chosen_customers",
    ] {
        object.remove(key);
    }
    let mut resumed: photo_organizer::OrganizationSession = serde_json::from_value(old).unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let forum = FakeProofForum::new();
    assert!(
        resumed
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    resumed.select_customer(0, "Customer").unwrap();
    assert!(
        resumed
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .is_empty()
    );
}

#[test]
fn existing_provisional_folder_can_be_explicitly_kept_separate_from_similar_post() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    fs::create_dir_all(settings.proof_folder.join("customer a")).unwrap();
    let forum = FakeProofForum::new();
    forum.create_customer_post("Customer A", "proof").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["customer a".into()],
    );
    session.refresh_catalog(&settings, &forum).unwrap();
    session.select_customer(0, "customer a").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    session.create_customer(0, "customer a").unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .unwrap()
            .failures
            .is_empty()
    );
    assert_eq!(ledger.customer_post("customer a").unwrap(), None);
}

#[test]
fn confirmation_refuses_to_move_when_forum_is_unavailable() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForumError, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let forum = FakeProofForum::new();
    forum.fail_next_call(ProofForumError::Unauthorized);
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, &forum)
            .is_err()
    );
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
}

#[test]
fn exact_duplicates_are_separated_before_customer_assignment() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "a/20260101_100000.jpg");
    file(&intake, "b/20260101_100000.jpg");
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let session = photo_organizer::OrganizationSession::new(review, vec![]);
    assert_eq!(
        session.groups.iter().map(|g| g.photos.len()).sum::<usize>(),
        1
    );
    assert_eq!(session.duplicates.len(), 1);
    assert_eq!(
        session.duplicates[0].path,
        Path::new("b/20260101_100000.jpg")
    );
    assert_eq!(
        session.duplicates[0].retained,
        Path::new("a/20260101_100000.jpg")
    );
    assert!(intake.join("b/20260101_100000.jpg").exists());
}

#[test]
fn confirmation_preserves_duplicate_and_held_photos_with_reasons() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    settings.photo_intake.duplicates_folder = Some(temp.path().join("duplicates"));
    settings.photo_intake.holding_folder = Some(temp.path().join("holding"));
    file(&intake, "a/20260101_100000.jpg");
    file(&intake, "b/20260101_100000.jpg");
    fs::write(intake.join("missing.jpg"), b"unknown").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.hold_group(1).unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(
        fs::read(temp.path().join("duplicates/b/20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
    assert_eq!(
        fs::read(temp.path().join("holding/missing.jpg")).unwrap(),
        b"unknown"
    );
    let held = photo_organizer::held_photos(&ledger).unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].reason, photo_organizer::HoldReason::MissingDate);
}

#[test]
fn holds_photos_beside_an_assigned_group_in_a_canonical_holding_folder() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    let holding = temp.path().join("holding");
    fs::create_dir(&holding).unwrap();
    // Windows canonicalization gives these paths a verbatim drive prefix,
    // which the holding move also derives from the opened holding folder.
    settings.photo_intake.holding_folder = Some(fs::canonicalize(&holding).unwrap());
    settings.photo_intake.duplicates_folder = None;
    file(&intake, "20260101_100000.jpg");
    fs::write(intake.join("later.jpg"), b"held").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.hold_photo(1, 0).unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    assert!(
        temp.path()
            .join("proof/Customer/2026-01-01/20260101_100000.jpg")
            .is_file()
    );
    assert_eq!(fs::read(holding.join("later.jpg")).unwrap(), b"held");
    assert!(!intake.join("later.jpg").exists());
}

#[test]
fn selected_held_photos_resume_cancel_and_retry_without_losing_others() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    let holding = temp.path().join("holding");
    settings.photo_intake.holding_folder = Some(holding.clone());
    file(&intake, "missing-a.jpg");
    fs::write(intake.join("missing-b.jpg"), b"other").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let mut initial = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    initial.hold_group(0).unwrap();
    assert!(
        initial
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    let held = photo_organizer::held_photos(&ledger).unwrap();
    assert_eq!(held.len(), 2);
    let selected = vec![held[0].path.clone()];
    let review =
        photo_organizer::OrganizationSession::from_held(&settings, &ledger, &selected).unwrap();
    review.save_draft(&settings, &ledger).unwrap();
    drop(review);
    let mut review = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert!(selected[0].exists());
    photo_organizer::OrganizationSession::cancel_draft(&settings, &ledger).unwrap();
    assert!(selected[0].exists());
    review
        .confirm_date(0, "2026-01-01".parse().unwrap())
        .unwrap();
    review.create_customer(0, "Customer").unwrap();
    let destination = settings
        .proof_folder
        .join("Customer/2026-01-01/missing-a.jpg");
    file(&settings.proof_folder, "Customer/2026-01-01/missing-a.jpg");
    assert_eq!(
        review
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    assert!(selected[0].exists());
    fs::remove_file(&destination).unwrap();
    let mut review = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert!(
        review
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    assert_eq!(fs::read(destination).unwrap(), b"unchanged");
    assert!(!selected[0].exists());
    let remaining = photo_organizer::held_photos(&ledger).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(
        remaining[0].reason,
        photo_organizer::HoldReason::MissingDate
    );
    assert!(remaining[0].path.exists());
}

#[test]
fn holding_a_selected_held_photo_again_updates_its_recoverable_reason() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    settings.photo_intake.holding_folder = Some(temp.path().join("holding"));
    file(&temp.path().join("intake"), "missing.jpg");
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.hold_group(0).unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    let selected = vec![
        photo_organizer::held_photos(&ledger).unwrap()[0]
            .path
            .clone(),
    ];
    let mut session =
        photo_organizer::OrganizationSession::from_held(&settings, &ledger, &selected).unwrap();
    session.hold_photo(0, 0).unwrap();
    fs::write(&selected[0], b"changed").unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    let held = photo_organizer::held_photos(&ledger).unwrap();
    assert_eq!(held[0].reason, photo_organizer::HoldReason::MissingDate);
    assert_eq!(held[0].source, temp.path().join("intake/missing.jpg"));
    assert_eq!(fs::read(&selected[0]).unwrap(), b"changed");
    fs::write(&selected[0], b"unchanged").unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    let held = photo_organizer::held_photos(&ledger).unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].reason, photo_organizer::HoldReason::ManualHold);
    assert_eq!(held[0].source, temp.path().join("intake/missing.jpg"));
    assert_eq!(fs::read(&held[0].path).unwrap(), b"unchanged");
    assert!(photo_organizer::OrganizationSession::from_held(&settings, &ledger, &selected).is_ok());
}

#[test]
fn accepted_move_recovers_after_restart_without_accepting_conflicting_bytes() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "a/20260101_100000.jpg");
    fs::create_dir_all(&settings.proof_folder).unwrap();
    fs::write(settings.proof_folder.join("Customer"), b"block").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.session_staff = Some("Ayu".into());
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    fs::remove_file(settings.proof_folder.join("Customer")).unwrap();
    let destination = settings
        .proof_folder
        .join("Customer/2026-01-01/20260101_100000.jpg");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::rename(intake.join("a/20260101_100000.jpg"), &destination).unwrap();
    fs::write(&destination, b"conflict").unwrap();
    drop(ledger);
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(!result.failures.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), b"conflict");
    fs::write(&destination, b"unchanged").unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(fs::read(destination).unwrap(), b"unchanged");
    assert_eq!(
        ledger
            .delivery_staff("Customer", jiff::civil::date(2026, 1, 1))
            .unwrap()
            .as_deref(),
        Some("Ayu")
    );
}

#[test]
fn interrupted_copy_never_removes_a_changed_source() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    fs::create_dir_all(&settings.proof_folder).unwrap();
    fs::write(settings.proof_folder.join("Customer"), b"block").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    fs::remove_file(settings.proof_folder.join("Customer")).unwrap();
    let source = intake.join("20260101_100000.jpg");
    let destination = settings
        .proof_folder
        .join("Customer/2026-01-01/20260101_100000.jpg");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::copy(&source, &destination).unwrap();
    fs::write(&source, b"changed").unwrap();
    drop(ledger);
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    assert_eq!(fs::read(&source).unwrap(), b"changed");
    assert_eq!(fs::read(&destination).unwrap(), b"unchanged");
    fs::write(&source, b"unchanged").unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    assert!(!source.exists());
    assert_eq!(fs::read(destination).unwrap(), b"unchanged");
}

#[test]
fn duplicate_collision_survives_restart_and_can_be_retried() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    let duplicates = temp.path().join("duplicates");
    settings.photo_intake.duplicates_folder = Some(duplicates.clone());
    file(&intake, "a/20260101_100000.jpg");
    file(&intake, "b/20260101_100000.jpg");
    file(&duplicates, "b/20260101_100000.jpg");
    fs::write(duplicates.join("b/20260101_100000.jpg"), b"existing").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    assert_eq!(
        fs::read(duplicates.join("b/20260101_100000.jpg")).unwrap(),
        b"existing"
    );
    assert!(intake.join("a/20260101_100000.jpg").exists());
    assert!(intake.join("b/20260101_100000.jpg").exists());
    drop(ledger);
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert_eq!(session.failures.len(), 1);
    fs::remove_file(duplicates.join("b/20260101_100000.jpg")).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(
        result.duplicates[0].retained,
        Path::new("a/20260101_100000.jpg")
    );
    assert_eq!(
        fs::read(duplicates.join("b/20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
}

#[test]
fn holding_collision_remains_visible_and_retryable_after_restart() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    let holding = temp.path().join("holding");
    settings.photo_intake.holding_folder = Some(holding.clone());
    file(&intake, "missing.jpg");
    file(&holding, "missing.jpg");
    fs::write(holding.join("missing.jpg"), b"existing").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec![],
    );
    session.hold_group(0).unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    assert_eq!(fs::read(holding.join("missing.jpg")).unwrap(), b"existing");
    assert_eq!(fs::read(intake.join("missing.jpg")).unwrap(), b"unchanged");
    assert!(!photo_organizer::held_photos(&ledger).unwrap()[0].moved);
    drop(ledger);
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert_eq!(session.failures.len(), 1);
    fs::remove_file(holding.join("missing.jpg")).unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    assert_eq!(fs::read(holding.join("missing.jpg")).unwrap(), b"unchanged");
    assert!(photo_organizer::held_photos(&ledger).unwrap()[0].moved);
}

#[test]
fn staff_can_review_split_merge_and_reassign_without_moving_photos() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    file(&intake, "20260101_100100.jpg");
    file(&intake, "20260101_120000.jpg");
    fs::write(intake.join("20260101_100100.jpg"), b"other 1").unwrap();
    fs::write(intake.join("20260101_120000.jpg"), b"other 2").unwrap();
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let mut session =
        photo_organizer::OrganizationSession::new(review, vec!["Puskesmas Ubung".into()]);
    assert_eq!(
        session.similar_customers(" puskesmas  ubung "),
        ["Puskesmas Ubung"]
    );
    session.select_customer(0, "Puskesmas Ubung").unwrap();
    session.split(0, 1).unwrap();
    session.move_photo(1, 0, 2).unwrap();
    session.merge(0).unwrap();
    assert_eq!(session.groups.len(), 1);
    assert_eq!(session.groups[0].photos.len(), 3);
    assert_eq!(
        fs::read(intake.join("20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
}

#[cfg(unix)]
#[test]
fn confirmation_rejects_redirected_intake_and_delivery_directories() {
    use std::os::unix::fs::symlink;
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "phone/20260101_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    fs::rename(intake.join("phone"), temp.path().join("outside")).unwrap();
    symlink(temp.path().join("outside"), intake.join("phone")).unwrap();
    let report = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert_eq!(report.failures.len(), 1);
    assert!(temp.path().join("outside/20260101_100000.jpg").exists());
    fs::remove_file(intake.join("phone")).unwrap();
    fs::rename(temp.path().join("outside"), intake.join("phone")).unwrap();
    fs::create_dir_all(temp.path().join("outside")).unwrap();
    fs::create_dir_all(&settings.proof_folder).unwrap();
    fs::remove_dir_all(settings.proof_folder.join("Customer")).unwrap();
    symlink(
        temp.path().join("outside"),
        settings.proof_folder.join("Customer"),
    )
    .unwrap();
    let report = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert_eq!(report.failures.len(), 1);
    assert!(intake.join("phone/20260101_100000.jpg").exists());
    assert!(!temp.path().join("outside/2026-01-01").exists());
}

#[cfg(windows)]
#[test]
fn case_only_new_customer_cannot_reuse_existing_customer_folder() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    fs::create_dir_all(settings.proof_folder.join("Customer")).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.create_customer(0, "customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert_eq!(result.failures.len(), 1);
    assert!(temp.path().join("intake/20260101_100000.jpg").exists());
    assert!(!settings.proof_folder.join("Customer/2026-01-01").exists());
}

#[test]
fn confirmation_merges_groups_and_persists_responsible_staff() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    file(&intake, "20260101_120000.jpg");
    fs::write(intake.join("20260101_120000.jpg"), b"other").unwrap();
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let mut session = photo_organizer::OrganizationSession::new(review, vec!["Customer".into()]);
    session.session_staff = Some("Ayu".into());
    session.select_customer(0, "Customer").unwrap();
    session.select_customer(1, "Customer").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(result.moved.len(), 2);
    let delivery = temp.path().join("proof/Customer/2026-01-01");
    assert_eq!(
        fs::read(delivery.join("20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
    assert_eq!(
        fs::read(delivery.join("20260101_120000.jpg")).unwrap(),
        b"other"
    );
    assert!(!intake.join("20260101_100000.jpg").exists());
    assert!(!temp.path().join("proof/Customer/.metadata").exists());
    drop(ledger);
    let ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        ledger
            .delivery_staff("Customer", jiff::civil::date(2026, 1, 1))
            .unwrap()
            .as_deref(),
        Some("Ayu")
    );
}

#[test]
fn organization_draft_resumes_and_cancel_leaves_photos_in_intake() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.session_staff = Some("Ayu".into());
    let db = temp.path().join("ledger.sqlite3");
    let ledger = UploadLedger::open(&db).unwrap();
    session.save_draft(&settings, &ledger).unwrap();
    drop(ledger);
    let ledger = UploadLedger::open(&db).unwrap();
    let resumed = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert_eq!(resumed.groups[0].customer.as_deref(), Some("Customer"));
    assert_eq!(resumed.session_staff.as_deref(), Some("Ayu"));
    photo_organizer::OrganizationSession::cancel_draft(&settings, &ledger).unwrap();
    assert!(
        photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        fs::read(intake.join("20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
}

#[test]
fn failed_collision_stays_retryable_without_clobbering_existing_photo() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    let destination = temp
        .path()
        .join("proof/Customer/2026-01-01/20260101_100000.jpg");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::write(&destination, b"existing").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert_eq!(result.failures.len(), 1);
    assert!(result.moved.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), b"existing");
    assert_eq!(
        fs::read(intake.join("20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
    fs::write(&destination, b"unchanged").unwrap();
    assert_eq!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .len(),
        1
    );
    assert_eq!(
        fs::read(intake.join("20260101_100000.jpg")).unwrap(),
        b"unchanged"
    );
    fs::remove_file(&destination).unwrap();
    let result = session
        .confirm_with_forum(
            &settings,
            &mut ledger,
            &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new(),
        )
        .unwrap();
    assert!(result.failures.is_empty());
    assert_eq!(fs::read(destination).unwrap(), b"unchanged");
}

#[test]
fn confirmation_writes_marker_only_for_known_customer_post() {
    use warehouse_delivery_proof::{
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_ledger::UploadLedger,
    };
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    let forum = FakeProofForum::new();
    let post = forum.create_customer_post("Customer", "Customer").unwrap();
    ledger.record_customer_post("Customer", &post.id).unwrap();
    let result = session
        .confirm_with_forum(&settings, &mut ledger, &forum)
        .unwrap();
    assert!(result.failures.is_empty());
    assert!(temp.path().join("proof/Customer/.metadata").is_file());
}

#[test]
fn incomplete_review_never_moves_and_explicit_new_customer_is_distinct() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    file(&intake, "missing.jpg");
    fs::write(intake.join("missing.jpg"), b"other").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer A".into()],
    );
    assert_eq!(session.similar_customers("customer  a"), ["Customer A"]);
    session.create_customer(0, "customer  a").unwrap();
    let mut ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .is_err()
    );
    assert!(intake.join("20260101_100000.jpg").exists());
    assert!(!settings.proof_folder.exists());
}

#[test]
fn confirmed_create_new_reuses_only_reviewed_similarity_decisions() {
    use jiff::civil::date;
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };

    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    fs::create_dir_all(settings.proof_folder.join("Customer A")).unwrap();
    let forum = Arc::new(FakeProofForum::new());
    forum.create_customer_post("Customer A", "first").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer A".into()],
    );
    session.create_customer(0, "Customer  A").unwrap();
    session.save_draft(&settings, &ledger).unwrap();
    let mut resumed = photo_organizer::OrganizationSession::load_draft(&settings, &ledger)
        .unwrap()
        .unwrap();
    assert!(
        resumed
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db,
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    assert!(engine.scan().unwrap().customer_name_warnings.is_empty());
    forum.create_customer_post("CUSTOMER A", "first").unwrap();
    let warnings = engine.scan().unwrap().customer_name_warnings;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].existing_title, "CUSTOMER A");
    assert!(engine.upload_pass().is_err());
    engine.decide_similar_customer("Customer  A", None).unwrap();
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
}

#[test]
fn confirmed_create_new_uploads_without_a_second_decision() {
    use jiff::civil::date;
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };

    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    fs::create_dir_all(settings.proof_folder.join("Customer A")).unwrap();
    let forum = Arc::new(FakeProofForum::new());
    forum.create_customer_post("Customer A", "first").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer A".into()],
    );
    session.create_customer(0, "Customer  A").unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db,
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    assert!(engine.scan().unwrap().customer_name_warnings.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
    assert_eq!(forum.customer_posts_titled("Customer  A").len(), 1);
}

#[test]
fn per_delivery_override_survives_reopening() {
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "20260101_100000.jpg");
    file(&intake, "20260102_100000.jpg");
    fs::write(intake.join("20260102_100000.jpg"), b"other").unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.session_staff = Some("Ayu".into());
    session.select_customer(0, "Customer").unwrap();
    session.select_customer(1, "Customer").unwrap();
    session.groups[1].staff_override = Some("Budi".into());
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    drop(ledger);
    let ledger = UploadLedger::open(&db).unwrap();
    assert_eq!(
        ledger
            .delivery_staff("Customer", jiff::civil::date(2026, 1, 1))
            .unwrap()
            .as_deref(),
        Some("Ayu")
    );
    assert_eq!(
        ledger
            .delivery_staff("Customer", jiff::civil::date(2026, 1, 2))
            .unwrap()
            .as_deref(),
        Some("Budi")
    );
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

#[test]
fn validates_a_canonical_intake_with_no_review_folder() {
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    fs::create_dir(&intake).unwrap();
    // Windows canonicalization gives this path a verbatim drive prefix.
    settings.photo_intake.intake_folder = Some(fs::canonicalize(intake).unwrap());
    settings.photo_intake.holding_folder = None;
    photo_organizer::validate_folders(&settings).unwrap();
}

#[test]
fn settings_reject_unsafe_folder_pairs_before_directories_exist() {
    let (temp, mut settings) = fixture();
    let base = temp.path();
    let intake = base.join("intake");
    settings.photo_intake.intake_folder = Some(intake.clone());
    settings.photo_intake.duplicates_folder = Some(base.join("duplicates"));
    settings.photo_intake.holding_folder = Some(base.join("holding"));
    settings.proof_folder = base.join("proof");
    assert!(photo_organizer::validate_folders(&settings).is_ok());
    for (a, b) in [
        (0, 1),
        (0, 2),
        (0, 4),
        (1, 2),
        (1, 3),
        (1, 4),
        (2, 3),
        (2, 4),
        (3, 4),
    ] {
        for reversed in [false, true] {
            let mut candidate = settings.clone();
            let mut paths = [
                intake.clone(),
                base.join("duplicates"),
                base.join("holding"),
                intake.join("Review"),
                base.join("proof"),
            ];
            if a == 3 || b == 3 {
                let other = if a == 3 { b } else { a };
                paths[other] = if reversed {
                    intake.clone()
                } else {
                    intake.join("Review/child")
                };
            } else if a == 0 && b == 1 && !reversed {
                paths[b] = paths[a].clone();
            } else if reversed {
                paths[a] = base.join("overlap/child");
                paths[b] = base.join("overlap");
            } else {
                paths[a] = base.join("overlap");
                paths[b] = base.join("overlap/child");
            }
            candidate.photo_intake.intake_folder = Some(paths[0].clone());
            candidate.photo_intake.duplicates_folder = Some(paths[1].clone());
            candidate.photo_intake.holding_folder = Some(paths[2].clone());
            candidate.proof_folder = paths[4].clone();
            assert!(
                photo_organizer::validate_folders(&candidate).is_err(),
                "pair {a} {b} reversed {reversed}"
            );
        }
    }
    settings.photo_intake.duplicates_folder = Some(intake.join("phone/duplicates"));
    assert!(photo_organizer::validate_folders(&settings).is_ok());
}

#[cfg(unix)]
#[test]
fn settings_detect_aliases_with_missing_descendants() {
    use std::os::unix::fs::symlink;
    let (temp, mut settings) = fixture();
    fs::create_dir_all(temp.path().join("shared")).unwrap();
    symlink(temp.path().join("shared"), temp.path().join("alias")).unwrap();
    settings.photo_intake.intake_folder = Some(temp.path().join("intake"));
    settings.photo_intake.duplicates_folder = Some(temp.path().join("shared/new"));
    settings.photo_intake.holding_folder = Some(temp.path().join("alias/new/child"));
    assert!(photo_organizer::validate_folders(&settings).is_err());
    symlink(temp.path().join("missing"), temp.path().join("dangling")).unwrap();
    settings.photo_intake.duplicates_folder = Some(temp.path().join("dangling/new"));
    settings.photo_intake.holding_folder = Some(temp.path().join("holding"));
    assert!(photo_organizer::validate_folders(&settings).is_err());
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

#[test]
fn groups_photos_by_rolling_capture_gap() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    for name in [
        "IMG_20260101_090000.jpg",
        "20260101_092900.jpg",
        "20260101_095800.jpg",
        "20260101_110000.jpg",
    ] {
        file(&intake, name);
    }
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.groups.len(), 2);
    assert_eq!(review.groups[0].photos.len(), 3);
    assert_eq!(review.groups[1].photos.len(), 1);
}

#[test]
fn date_only_and_missing_dates_are_reviewable() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    for name in ["20260101.jpg", "IMG_20260101.jpg", "unknown.jpg"] {
        file(&intake, name);
    }
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let dated = review.groups.iter().find(|g| g.date.is_some()).unwrap();
    assert_eq!(dated.photos.len(), 2);
    assert!(dated.photos.iter().all(|p| {
        p.warnings
            .contains(&photo_organizer::PhotoWarning::MissingTime)
    }));
    let missing = review.groups.iter().find(|g| g.date.is_none()).unwrap();
    assert!(
        missing.photos[0]
            .warnings
            .contains(&photo_organizer::PhotoWarning::MissingDate)
    );
}

#[test]
fn exif_rescues_and_corroborates_filenames() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    fs::create_dir_all(&intake).unwrap();
    // A JPEG APP1 Exif segment with one TIFF DateTime field.
    let mut tiff = b"II\x2a\0\x08\0\0\0\x01\0\x32\x01\x02\0\x14\0\0\0\x1a\0\0\0\0\0\0\0".to_vec();
    tiff.extend_from_slice(b"2026:01:01 09:00:00\0");
    let mut jpeg = b"\xff\xd8\xff\xe1".to_vec();
    jpeg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(b"\xff\xd9");
    for name in [
        "unknown.jpg",
        "20260101.jpg",
        "20260101_100000.jpg",
        "20260101_090000.jpg",
        "20260102.jpg",
        "20261301_090000.jpg",
    ] {
        fs::write(intake.join(name), &jpeg).unwrap();
    }
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let photos: Vec<_> = review.groups.iter().flat_map(|g| &g.photos).collect();
    let get = |name: &str| photos.iter().find(|p| p.path == Path::new(name)).unwrap();
    assert_eq!(
        get("unknown.jpg").timestamp.unwrap().to_string(),
        "2026-01-01T09:00:00"
    );
    assert!(get("20260101.jpg").warnings.is_empty());
    assert!(get("20260101_090000.jpg").warnings.is_empty());
    let conflict = get("20260101_100000.jpg");
    assert_eq!(
        conflict.timestamp.unwrap().to_string(),
        "2026-01-01T10:00:00"
    );
    assert!(
        conflict
            .warnings
            .contains(&photo_organizer::PhotoWarning::MetadataConflict)
    );
    let date_conflict = get("20260102.jpg");
    assert_eq!(
        date_conflict.timestamp.unwrap().to_string(),
        "2026-01-02T09:00:00"
    );
    assert!(
        date_conflict
            .warnings
            .contains(&photo_organizer::PhotoWarning::MetadataConflict)
    );
    assert_eq!(
        get("20261301_090000.jpg").timestamp.unwrap().to_string(),
        "2026-01-01T09:00:00"
    );
}

#[test]
fn configurable_gap_uses_strict_boundary_and_survives_settings_reload() {
    let (temp, mut settings) = fixture();
    let intake = temp.path().join("intake");
    for name in [
        "20260101_090000.jpg",
        "20260101_091000.jpg",
        "20260101_092001.jpg",
    ] {
        file(&intake, name);
    }
    settings.photo_intake.rolling_gap_minutes = 10;
    let path = temp.path().join("gap.json");
    settings.save(&path).unwrap();
    let settings = Settings::load(&path).unwrap();
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.groups.len(), 2);
    assert_eq!(review.groups[0].photos.len(), 2);
}

#[test]
fn gps_is_evidence_not_a_grouping_factor() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    fs::create_dir_all(&intake).unwrap();
    let mut tiff = b"II\x2a\0\x08\0\0\0\x01\0\x25\x88\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0".to_vec();
    tiff.extend_from_slice(b"\x04\0");
    tiff.extend_from_slice(b"\x01\0\x02\0\x02\0\0\0S\0\0\0");
    tiff.extend_from_slice(b"\x02\0\x05\0\x03\0\0\0\x50\0\0\0");
    tiff.extend_from_slice(b"\x03\0\x02\0\x02\0\0\0E\0\0\0");
    tiff.extend_from_slice(b"\x04\0\x05\0\x03\0\0\0\x68\0\0\0");
    tiff.extend_from_slice(b"\0\0\0\0");
    for n in [8u32, 30, 0, 115, 12, 0] {
        tiff.extend_from_slice(&n.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
    }
    let mut jpeg = b"\xff\xd8\xff\xe1".to_vec();
    jpeg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(b"\xff\xd9");
    fs::write(intake.join("20260101_090000.jpg"), jpeg).unwrap();
    file(&intake, "20260101_090100.jpg");
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(review.groups.len(), 1);
    let gps = review.groups[0].photos[0].gps.as_ref().unwrap();
    assert!(gps.contains('8') && gps.contains("115"), "{gps}");
}

#[test]
fn full_filename_timestamp_takes_precedence_over_earlier_date() {
    let (temp, settings) = fixture();
    file(
        &temp.path().join("intake"),
        "20250101_export_20260101_090000.jpg",
    );
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    assert_eq!(
        review.groups[0].photos[0].timestamp.unwrap().to_string(),
        "2026-01-01T09:00:00"
    );
}

#[test]
fn png_heic_and_heif_exif_supply_capture_time() {
    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    fs::create_dir_all(&intake).unwrap();
    fs::write(
        intake.join("photo.png"),
        include_bytes!("fixtures/organizer-exif.png"),
    )
    .unwrap();
    for name in ["photo.heic", "photo.heif"] {
        fs::write(
            intake.join(name),
            include_bytes!("fixtures/organizer-exif.heic"),
        )
        .unwrap();
    }
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let photos: Vec<_> = review.groups.iter().flat_map(|g| &g.photos).collect();
    assert_eq!(photos.len(), 3);
    for photo in photos {
        assert_eq!(
            photo.timestamp.unwrap().to_string(),
            "2026-01-01T09:00:00",
            "{}",
            photo.path.display()
        );
        assert!(photo.warnings.is_empty());
    }
}

#[test]
fn confirmed_session_uploads_only_retained_photos_to_the_linked_post() {
    use jiff::civil::date;
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };

    let (temp, settings) = fixture();
    let intake = temp.path().join("intake");
    file(&intake, "a/20260101_100000.jpg");
    file(&intake, "b/20260101_100000.jpg");
    fs::write(intake.join("missing.jpg"), b"unresolved").unwrap();
    let forum = Arc::new(FakeProofForum::new());
    let post = forum.create_customer_post("Customer", "Customer").unwrap();
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    ledger.record_customer_post("Customer", &post.id).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    session.hold_group(1).unwrap();
    let result = session
        .confirm_with_forum(&settings, &mut ledger, forum.as_ref())
        .unwrap();
    assert!(result.failures.is_empty());
    drop(ledger);

    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db,
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    let scan = engine.scan().unwrap();
    assert_eq!(scan.deliveries.len(), 1);
    assert_eq!(scan.deliveries[0].pending_photos.len(), 1);
    assert!(scan.unplaced_photos.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
    let posts = forum.customer_posts();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].id, post.id);
    assert_eq!(posts[0].messages.len(), 2);
    assert_eq!(posts[0].messages[1].label, "1 Januari 2026");
    assert_eq!(posts[0].messages[1].attachments.len(), 1);
    assert_eq!(posts[0].messages[1].attachments[0].bytes, b"unchanged");
    assert!(
        temp.path()
            .join("intake/phone/duplicates/b/20260101_100000.jpg")
            .is_file()
    );
    assert!(temp.path().join("intake/holding/missing.jpg").is_file());

    let delivery = settings.proof_folder.join("Customer/2026-01-01");
    fs::rename(
        delivery.join("20260101_100000.jpg"),
        delivery.join("renamed.jpg"),
    )
    .unwrap();
    let scan = engine.scan().unwrap();
    assert!(scan.deliveries[0].pending_photos.is_empty());
    assert_eq!(
        scan.deliveries[0].uploaded_photos,
        [delivery.join("renamed.jpg")]
    );
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(forum.customer_posts()[0].messages.len(), 2);
}

#[test]
fn organized_photo_matching_migrated_name_based_upload_is_not_uploaded_again() {
    use jiff::civil::date;
    use sha2::{Digest, Sha256};
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        database::{MIGRATIONS, checksum},
        proof_forum::{ProofForum, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };

    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let forum = Arc::new(FakeProofForum::new());
    let post = forum.create_customer_post("Customer", "Customer").unwrap();
    let db_path = temp.path().join("ledger.sqlite3");
    let db = rusqlite::Connection::open(&db_path).unwrap();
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
    let hash = format!("{:x}", Sha256::digest(b"unchanged"));
    db.execute("INSERT INTO uploaded_photos(customer, delivery_date, content_hash, message_id, attachment_id, local_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", ("Customer", "2026-01-01", hash, "message", "attachment", "/old/location.jpg")).unwrap();
    drop(db);

    let mut ledger = UploadLedger::open(&db_path).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    assert!(
        session
            .confirm_with_forum(&settings, &mut ledger, forum.as_ref())
            .unwrap()
            .failures
            .is_empty()
    );
    drop(ledger);
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db_path,
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    let scan = engine.scan().unwrap();
    assert!(scan.deliveries[0].pending_photos.is_empty());
    assert_eq!(
        scan.deliveries[0].uploaded_photos,
        [settings
            .proof_folder
            .join("Customer/2026-01-01/20260101_100000.jpg")]
    );
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 0);
    assert_eq!(forum.customer_posts()[0].messages.len(), 1);
}

#[test]
fn failed_upload_of_organized_photo_remains_pending_and_retries() {
    use jiff::civil::date;
    use std::sync::Arc;
    use warehouse_delivery_proof::{
        clock::FixedClock,
        proof_forum::{ProofForumError, fake::FakeProofForum},
        upload_engine::UploadEngine,
        upload_ledger::UploadLedger,
    };

    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let db = temp.path().join("ledger.sqlite3");
    let mut ledger = UploadLedger::open(&db).unwrap();
    let mut session = photo_organizer::OrganizationSession::new(
        photo_organizer::scan_intake(&settings).unwrap().unwrap(),
        vec!["Customer".into()],
    );
    session.select_customer(0, "Customer").unwrap();
    assert!(
        session
            .confirm_with_forum(
                &settings,
                &mut ledger,
                &warehouse_delivery_proof::proof_forum::fake::FakeProofForum::new()
            )
            .unwrap()
            .failures
            .is_empty()
    );
    drop(ledger);
    let forum = Arc::new(FakeProofForum::new());
    let engine = UploadEngine::new(
        &settings.proof_folder,
        forum.clone(),
        &db,
        Arc::new(FixedClock(date(2026, 12, 18))),
    );
    forum.fail_next_post_message(ProofForumError::Unavailable("connection reset".into()));
    assert!(engine.upload_pass().is_err());
    let scan = engine.scan().unwrap();
    assert_eq!(
        scan.deliveries[0].pending_photos,
        [settings
            .proof_folder
            .join("Customer/2026-01-01/20260101_100000.jpg")]
    );
    assert!(scan.deliveries[0].uploaded_photos.is_empty());
    assert_eq!(engine.upload_pass().unwrap().uploaded_photos, 1);
    assert_eq!(forum.customer_posts()[0].messages[1].attachments.len(), 1);
}

#[test]
fn a_warned_date_needs_review_until_it_is_confirmed_for_the_current_date() {
    let (temp, settings) = fixture();
    file(&temp.path().join("intake"), "20260101.jpg");
    file(&temp.path().join("intake"), "20260101_100000.jpg");
    let review = photo_organizer::scan_intake(&settings).unwrap().unwrap();
    let mut session = photo_organizer::OrganizationSession::new(review, vec![]);
    let warned = session
        .groups
        .iter()
        .position(|group| group.photos.iter().any(|photo| !photo.warnings.is_empty()))
        .unwrap();
    assert!(session.date_needs_review(warned));
    session
        .confirm_date(warned, jiff::civil::date(2026, 1, 1))
        .unwrap();
    assert!(!session.date_needs_review(warned));
    session
        .confirm_date(warned, jiff::civil::date(2026, 1, 2))
        .unwrap();
    assert!(!session.date_needs_review(warned), "confirmed again");
    session.groups[warned].date = Some(jiff::civil::date(2026, 1, 3));
    assert!(session.date_needs_review(warned), "the date changed since");
    assert!(!session.date_needs_review(99));
    assert_eq!(session.holding_root(), None);
}
