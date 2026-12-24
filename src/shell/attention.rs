//! Attention state and notification-channel policy, independent of the window.
use crate::attention_items::{ArchiveAttention, HeldItem};
use warehouse_delivery_proof::proof_forum::CustomerPost;
use warehouse_delivery_proof::upload_engine::{
    CustomerNameWarning, FolderAttention, IdentityAttentionScan, IdentityProblem, IdentityWarning,
};

#[derive(Default)]
pub(super) struct IdentityState {
    identity: Vec<IdentityWarning>,
    similar: Vec<CustomerNameWarning>,
    /// The posts a folder can be linked to, from the last lookup that worked.
    candidates: Vec<CustomerPost>,
    error: bool,
}

impl IdentityState {
    /// Returns true only for newly discovered warnings; failed lookups keep previous warnings.
    pub fn apply(&mut self, result: Result<IdentityAttentionScan, ()>) -> bool {
        let Ok(scan) = result else {
            self.error = true;
            return false;
        };
        let new = scan
            .identity_warnings
            .iter()
            .filter(|item| !matches!(item.problem, IdentityProblem::Renamed { kept: true, .. }))
            .any(|item| !self.identity.contains(item))
            || scan
                .customer_name_warnings
                .iter()
                .any(|item| !self.similar.contains(item));
        self.identity = scan.identity_warnings;
        self.error = scan.customer_name_warning_error.is_some();
        if !self.error {
            self.similar = scan.customer_name_warnings;
            self.candidates = scan.identity_candidates;
        }
        new
    }
    pub fn unconfigured(&mut self) {
        self.error = false;
    }

    pub fn needs_attention(&self) -> bool {
        self.error || self.identity_problems() > 0 || !self.similar.is_empty()
    }

    /// Folder identity problems staff must resolve; a rename staff already
    /// kept is settled.
    pub fn identity_problems(&self) -> usize {
        self.identity
            .iter()
            .filter(|item| !matches!(item.problem, IdentityProblem::Renamed { kept: true, .. }))
            .count()
    }

    /// What this archive reports for the Perlu Perhatian page, with its
    /// folders and Unplaced Photos from the last folder scan.
    pub fn archive(&self, folders: &FolderAttention) -> ArchiveAttention {
        ArchiveAttention {
            identity: self.identity.clone(),
            similar: self.similar.clone(),
            candidates: self.candidates.clone(),
            folders: folders.folders.clone(),
            unplaced: folders.unplaced_photos.clone(),
            check_failed: self.error,
        }
    }
}

pub(super) fn organizer_attention(
    settings: Option<&warehouse_delivery_proof::settings::Settings>,
    ledger: &warehouse_delivery_proof::upload_ledger::UploadLedger,
) -> Result<bool, String> {
    use warehouse_delivery_proof::photo_organizer::{OrganizationSession, held_photos};
    let held = held_photos(ledger).map_err(|error| error.to_string())?;
    let draft = match settings {
        Some(settings) if settings.photo_intake.intake_folder.is_some() => {
            OrganizationSession::load_draft(settings, ledger)?
        }
        _ => None,
    };
    Ok(!held.is_empty()
        || draft.is_some_and(|draft| {
            !draft.failures.is_empty()
                || !draft.held.is_empty()
                || !draft.groups.is_empty()
                || !draft.duplicates.is_empty()
        }))
}

/// Held photos waiting for staff: those the organizer already moved aside and
/// those held in the open draft.
pub(super) fn held_items(
    settings: Option<&warehouse_delivery_proof::settings::Settings>,
    ledger: &warehouse_delivery_proof::upload_ledger::UploadLedger,
) -> Result<Vec<HeldItem>, String> {
    use warehouse_delivery_proof::photo_organizer::{OrganizationSession, held_photos};
    let mut items: Vec<HeldItem> = held_photos(ledger)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|held| HeldItem {
            path: if held.moved { held.path } else { held.source },
            reason: held.reason,
            moved: held.moved,
            draft: false,
        })
        .collect();
    let draft = match settings {
        Some(settings) if settings.photo_intake.intake_folder.is_some() => {
            OrganizationSession::load_draft(settings, ledger)?
        }
        _ => None,
    };
    if let Some(draft) = draft {
        items.extend(draft.held.into_iter().map(|held| HeldItem {
            path: held.photo.path,
            reason: held.reason,
            moved: false,
            draft: true,
        }));
    }
    Ok(items)
}

/// Skip scans for an unconfigured installation, but retain real setup and scan
/// errors. `scan` gives `None` when its archive isn't configured (a
/// Customer-only installation has no Supplier archive).
pub(super) fn identity_attention(
    path: &std::path::Path,
    store: &dyn warehouse_delivery_proof::credentials::CredentialStore,
    scan: impl FnOnce() -> Result<
        Option<IdentityAttentionScan>,
        warehouse_delivery_proof::upload_engine::EngineError,
    >,
) -> Result<Option<IdentityAttentionScan>, warehouse_delivery_proof::upload_engine::EngineError> {
    use warehouse_delivery_proof::{
        notice::{Notice, keys},
        settings::Settings,
    };
    if !path.try_exists().map_err(|error| {
        Notice::new(keys::ERROR_SETTINGS_INVALID)
            .arg("path", path.display())
            .arg("detail", error)
    })? {
        return Ok(None);
    }
    let settings = Settings::load(path)?;
    if settings.proof_folder.as_os_str().is_empty()
        || settings.server_id.trim().is_empty()
        || settings.proof_forum_id.trim().is_empty()
    {
        return Ok(None);
    }
    let token = store
        .get()
        .map_err(|_| Notice::new(keys::ERROR_TOKEN_MISSING).arg("variable", "credential store"))?;
    if !token.is_some_and(|token| !token.trim().is_empty()) {
        return Ok(None);
    }
    scan()
}

#[derive(Default)]
pub(super) struct PendingModal(Vec<String>);

impl PendingModal {
    pub fn push(&mut self, message: String) {
        if !self.0.contains(&message) {
            self.0.push(message);
        }
    }
    pub fn take(&mut self) -> Option<String> {
        if self.0.is_empty() {
            None
        } else {
            Some(std::mem::take(&mut self.0).join("\n\n"))
        }
    }
}

#[derive(Default)]
pub(super) struct NotificationGate {
    last: std::collections::HashMap<String, std::time::Instant>,
}

impl NotificationGate {
    pub fn admit(&mut self, message: &str, now: std::time::Instant) -> bool {
        if self.last.get(message).is_some_and(|last| {
            now.saturating_duration_since(*last) < std::time::Duration::from_secs(60)
        }) {
            return false;
        }
        self.last.insert(message.to_owned(), now);
        true
    }
}

pub(super) trait Notifier {
    fn send(&self, message: &str) -> bool;
}

/// Tags every operating-system notification the shell posts. Posting again
/// replaces the earlier one; all of them lead to Perlu Perhatian, which lists
/// every item.
pub(super) const NOTIFICATION_TAG: &str = "bukti-kirim/attention";

/// The page a clicked notification opens, or `None` for a tag that isn't ours.
pub(super) fn page_for_notification(tag: &str) -> Option<super::page::Page> {
    (tag == NOTIFICATION_TAG).then_some(super::page::Page::Attention)
}

/// Posts through GPUI (Windows toast, freedesktop notification). GPUI cannot
/// report whether the system showed it, so a post counts as delivered.
pub(super) struct DesktopNotifier<'a>(pub &'a gpui_kit::App);

impl Notifier for DesktopNotifier<'_> {
    fn send(&self, message: &str) -> bool {
        self.0
            .show_system_notification(gpui_kit::SystemNotification {
                tag: NOTIFICATION_TAG.into(),
                title: crate::build_info::DISPLAY_NAME.into(),
                body: message.to_owned().into(),
                actions: Vec::new(),
            });
        true
    }
}

pub(super) fn deliver(notifier: &impl Notifier, message: &str) -> bool {
    notifier.send(message)
}

/// The persistent in-app surface can be reopened through the tray even without a window.
pub(super) fn modal_required(
    os_delivered: bool,
    window_available: bool,
    tray_available: bool,
) -> bool {
    !os_delivered && !window_available && !tray_available
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use warehouse_delivery_proof::upload_engine::{IdentityProblem, IdentityWarning};

    fn scan(warnings: Vec<IdentityWarning>) -> IdentityAttentionScan {
        IdentityAttentionScan {
            identity_warnings: warnings,
            customer_name_warnings: vec![],
            identity_candidates: vec![],
            customer_name_warning_error: None,
        }
    }
    #[test]
    fn repeated_notifications_are_throttled_per_message() {
        let now = std::time::Instant::now();
        let mut gate = NotificationGate::default();
        assert!(gate.admit("identity", now));
        assert!(!gate.admit("identity", now));
        assert!(gate.admit("organizer", now));
        assert!(gate.admit("identity", now + std::time::Duration::from_secs(60)));
    }

    #[test]
    fn warnings_survive_failures_and_repeated_scans_do_not_renotify() {
        let warning = IdentityWarning {
            customer: "Customer".into(),
            problem: IdentityProblem::MissingMarker,
            can_restore: true,
        };
        let mut state = IdentityState::default();
        assert!(state.apply(Ok(scan(vec![warning.clone()]))));
        assert!(!state.apply(Ok(scan(vec![warning.clone()]))));
        assert!(!state.apply(Err(())));
        assert!(state.needs_attention());
        assert!(!state.apply(Ok(scan(vec![warning]))));
        assert!(!state.apply(Ok(scan(vec![]))));
        assert!(!state.needs_attention());
    }
    #[test]
    fn unconfigured_clears_only_scan_errors_not_known_warnings() {
        let mut state = IdentityState::default();
        state.apply(Err(()));
        assert!(state.needs_attention());
        state.unconfigured();
        assert!(!state.needs_attention());
        state.apply(Ok(scan(vec![IdentityWarning {
            customer: "Customer".into(),
            problem: IdentityProblem::MissingMarker,
            can_restore: true,
        }])));
        state.apply(Err(()));
        state.unconfigured();
        assert!(state.needs_attention());
    }

    #[test]
    fn failed_remote_lookup_keeps_existing_similarity_until_a_successful_refresh() {
        use warehouse_delivery_proof::proof_forum::ProofForumError;
        let similar = CustomerNameWarning {
            customer: "customer".into(),
            existing_title: "Customer".into(),
        };
        let mut state = IdentityState::default();
        let mut first = scan(vec![]);
        first.customer_name_warnings.push(similar.clone());
        assert!(state.apply(Ok(first)));
        let mut offline = scan(vec![]);
        offline.customer_name_warning_error =
            Some(ProofForumError::Unavailable("offline".into()).into());
        assert!(!state.apply(Ok(offline)));
        assert!(state.needs_attention());
        let mut recovered = scan(vec![]);
        recovered.customer_name_warnings.push(similar);
        assert!(!state.apply(Ok(recovered)));
        assert!(state.needs_attention());
        assert!(!state.apply(Ok(scan(vec![]))));
        assert!(!state.needs_attention());
    }
    #[test]
    fn attention_count_adds_both_archives_and_held_photos_but_not_settled_renames() {
        use crate::attention_items::collect;
        use warehouse_delivery_proof::photo_organizer::HoldReason;
        use warehouse_delivery_proof::proof_forum::ProofForumError;
        use warehouse_delivery_proof::upload_engine::{UnplacedPhoto, UnplacedReason};
        let warning = |customer: &str, problem| IdentityWarning {
            customer: customer.into(),
            problem,
            can_restore: true,
        };
        let mut customer = scan(vec![
            warning("A", IdentityProblem::MissingMarker),
            warning(
                "B",
                IdentityProblem::Renamed {
                    old_name: "Old B".into(),
                    kept: true,
                },
            ),
        ]);
        customer.customer_name_warnings.push(CustomerNameWarning {
            customer: "customer".into(),
            existing_title: "Customer".into(),
        });
        let mut supplier = scan(vec![warning("C", IdentityProblem::MissingMarker)]);
        supplier.customer_name_warning_error =
            Some(ProofForumError::Unavailable("offline".into()).into());
        let mut states = [IdentityState::default(), IdentityState::default()];
        states[0].apply(Ok(customer));
        states[1].apply(Ok(supplier));
        let folders = FolderAttention {
            folders: vec!["A".into()],
            unplaced_photos: vec![UnplacedPhoto {
                path: "/proof/loose.jpg".into(),
                reason: UnplacedReason::Root,
            }],
        };
        let held: Vec<_> = (0..3)
            .map(|index| HeldItem {
                path: format!("/holding/{index}.jpg").into(),
                reason: HoldReason::ManualHold,
                moved: true,
                draft: false,
            })
            .collect();

        let archives = [
            states[0].archive(&folders),
            states[1].archive(&Default::default()),
        ];
        assert_eq!(archives[0].folders, ["A"]);
        assert_eq!(archives.each_ref().map(|a| a.check_failed), [false, true]);
        let collected = collect(&archives, &held);
        // A, the similar name, C, the failed Supplier check, 3 held, 1 unplaced.
        assert_eq!(collected.total(), 8);
        assert_eq!(
            collect(&Default::default(), &[]).total(),
            0,
            "nothing waiting shows no count"
        );
    }

    #[test]
    fn candidates_survive_a_failed_lookup() {
        use warehouse_delivery_proof::proof_forum::{CustomerPostId, ProofForumError};
        let post = CustomerPost {
            id: CustomerPostId("1".into()),
            title: "Customer".into(),
            archived: false,
        };
        let mut state = IdentityState::default();
        let mut first = scan(vec![]);
        first.identity_candidates.push(post.clone());
        state.apply(Ok(first));
        let mut offline = scan(vec![]);
        offline.customer_name_warning_error =
            Some(ProofForumError::Unavailable("offline".into()).into());
        state.apply(Ok(offline));
        assert_eq!(state.archive(&Default::default()).candidates, [post]);
    }

    #[test]
    fn clicking_our_notification_opens_attention_and_others_nothing() {
        use super::super::page::Page;
        assert_eq!(
            page_for_notification(NOTIFICATION_TAG),
            Some(Page::Attention)
        );
        assert_eq!(page_for_notification("gpui-component/notification/x"), None);
        assert_eq!(page_for_notification(""), None);
    }

    #[test]
    fn notifier_result_selects_real_fallback_policy() {
        struct Fake {
            called: Cell<usize>,
            result: bool,
        }
        impl Notifier for Fake {
            fn send(&self, message: &str) -> bool {
                assert_eq!(message, "review");
                self.called.set(self.called.get() + 1);
                self.result
            }
        }
        for result in [false, true] {
            let notifier = Fake {
                called: Cell::new(0),
                result,
            };
            let delivered = deliver(&notifier, "review");
            assert_eq!(notifier.called.get(), 1);
            assert_eq!(modal_required(delivered, false, false), !result);
            assert!(!modal_required(delivered, false, true));
            assert!(!modal_required(delivered, true, false));
        }
    }
    #[test]
    fn unresolved_draft_remains_attention_after_reopening_ledger() {
        use warehouse_delivery_proof::{
            photo_organizer::{self, OrganizationSession},
            settings::Settings,
            upload_ledger::UploadLedger,
        };
        let temp = tempfile::tempdir().unwrap();
        let intake = temp.path().join("intake");
        std::fs::create_dir_all(&intake).unwrap();
        std::fs::write(intake.join("20260101_100000.jpg"), b"photo").unwrap();
        let path = temp.path().join("settings.json");
        std::fs::write(&path, serde_json::json!({"proof_folder": temp.path().join("proof"), "server_id":"1", "proof_forum_id":"2", "photo_intake":{"intake_folder":intake}}).to_string()).unwrap();
        let settings = Settings::load(&path).unwrap();
        let db = temp.path().join("ledger.sqlite3");
        let ledger = UploadLedger::open(&db).unwrap();
        let session = OrganizationSession::new(
            photo_organizer::scan_intake(&settings).unwrap().unwrap(),
            vec![],
        );
        session.save_draft(&settings, &ledger).unwrap();
        drop(ledger);
        let ledger = UploadLedger::open(&db).unwrap();
        assert!(organizer_attention(Some(&settings), &ledger).unwrap());
        OrganizationSession::cancel_draft(&settings, &ledger).unwrap();
        assert!(!organizer_attention(Some(&settings), &ledger).unwrap());
    }

    #[test]
    fn customer_only_settings_ignore_absent_draft_but_still_report_held_photos() {
        use warehouse_delivery_proof::{
            photo_organizer::{self, OrganizationSession},
            settings::Settings,
            upload_ledger::UploadLedger,
        };
        let temp = tempfile::tempdir().unwrap();
        let intake = temp.path().join("intake");
        std::fs::create_dir_all(&intake).unwrap();
        std::fs::write(intake.join("missing.jpg"), b"photo").unwrap();
        let config = temp.path().join("settings.json");
        std::fs::write(&config, serde_json::json!({"proof_folder":temp.path().join("proof"),"server_id":"1","proof_forum_id":"2","photo_intake":{"intake_folder":intake,"holding_folder":temp.path().join("holding")}}).to_string()).unwrap();
        let mut settings = Settings::load(&config).unwrap();
        let ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
        let mut session = OrganizationSession::new(
            photo_organizer::scan_intake(&settings).unwrap().unwrap(),
            vec!["Customer".into()],
        );
        session.hold_group(0).unwrap();
        session.save_draft(&settings, &ledger).unwrap();
        assert!(organizer_attention(Some(&settings), &ledger).unwrap());
        settings.photo_intake.intake_folder = None;
        assert!(!organizer_attention(Some(&settings), &ledger).unwrap());
        let empty = UploadLedger::open(&temp.path().join("empty.sqlite3")).unwrap();
        assert!(!organizer_attention(Some(&settings), &empty).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn configured_organizer_preserves_invalid_draft_key_errors() {
        use std::os::unix::ffi::OsStringExt;
        use warehouse_delivery_proof::{settings::Settings, upload_ledger::UploadLedger};
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("settings.json");
        std::fs::write(&config, serde_json::json!({"proof_folder":temp.path().join("proof"),"server_id":"1","proof_forum_id":"2","photo_intake":{"intake_folder":temp.path().join("intake")}}).to_string()).unwrap();
        let mut settings = Settings::load(&config).unwrap();
        settings.photo_intake.intake_folder = Some(std::ffi::OsString::from_vec(vec![0xff]).into());
        let ledger = UploadLedger::open(&temp.path().join("ledger.sqlite3")).unwrap();
        assert!(organizer_attention(Some(&settings), &ledger).is_err());
    }

    #[test]
    fn duplicate_only_draft_requires_attention_after_restart() {
        use warehouse_delivery_proof::{
            photo_organizer::{self, OrganizationSession},
            settings::Settings,
            upload_ledger::UploadLedger,
        };
        let temp = tempfile::tempdir().unwrap();
        let intake = temp.path().join("intake");
        std::fs::create_dir_all(&intake).unwrap();
        std::fs::write(intake.join("20260101_100000.jpg"), b"photo").unwrap();
        std::fs::write(intake.join("20260101_100001.jpg"), b"photo").unwrap();
        let config = temp.path().join("settings.json");
        std::fs::write(&config, serde_json::json!({"proof_folder":temp.path().join("proof"),"server_id":"1","proof_forum_id":"2","photo_intake":{"intake_folder":intake}}).to_string()).unwrap();
        let settings = Settings::load(&config).unwrap();
        let db = temp.path().join("ledger.sqlite3");
        let ledger = UploadLedger::open(&db).unwrap();
        let mut session = OrganizationSession::new(
            photo_organizer::scan_intake(&settings).unwrap().unwrap(),
            vec![],
        );
        assert_eq!(session.duplicates.len(), 1);
        session.groups.clear();
        session.save_draft(&settings, &ledger).unwrap();
        drop(ledger);
        assert!(organizer_attention(Some(&settings), &UploadLedger::open(&db).unwrap()).unwrap());
    }

    #[test]
    fn unconfigured_identity_is_not_an_error_but_configured_failures_remain_errors() {
        use warehouse_delivery_proof::{
            credentials::{CredentialStore, MemoryCredentialStore},
            proof_forum::ProofForumError,
        };
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("settings.json");
        let store = MemoryCredentialStore::new();
        assert!(
            identity_attention(&config, &store, || panic!("must not scan"))
                .unwrap()
                .is_none()
        );
        std::fs::write(&config, serde_json::json!({"proof_folder":temp.path().join("proof"),"server_id":"1","proof_forum_id":"2"}).to_string()).unwrap();
        assert!(
            identity_attention(&config, &store, || panic!("must not scan"))
                .unwrap()
                .is_none()
        );
        store.set("token").unwrap();
        assert!(
            identity_attention(&config, &store, || Err(ProofForumError::Unavailable(
                "offline".into()
            )
            .into()))
            .is_err()
        );
        // A Customer-only installation has no Supplier archive to scan.
        assert!(
            identity_attention(&config, &store, || Ok(None))
                .unwrap()
                .is_none()
        );
        std::fs::write(&config, b"invalid").unwrap();
        assert!(identity_attention(&config, &store, || panic!("must not scan")).is_err());
    }

    #[test]
    fn supplier_identity_attention_is_kept_apart_from_customer_attention() {
        let warning = IdentityWarning {
            customer: "CV Maju".into(),
            problem: IdentityProblem::MissingMarker,
            can_restore: true,
        };
        let mut states: [IdentityState; 2] = Default::default();
        assert!(states[1].apply(Ok(scan(vec![warning]))));
        assert!(!states[0].apply(Ok(scan(vec![]))));
        assert!(!states[0].needs_attention());
        assert!(states[1].needs_attention());
    }

    #[test]
    fn concurrent_modal_fallbacks_retain_both_notices() {
        let mut pending = PendingModal::default();
        pending.push("identity".into());
        pending.push("organizer".into());
        pending.push("identity".into());
        assert_eq!(pending.take().as_deref(), Some("identity\n\norganizer"));
        assert!(pending.take().is_none());
    }

    #[test]
    fn fallback_only_without_any_available_surface() {
        for os in [false, true] {
            for window in [false, true] {
                for tray in [false, true] {
                    assert_eq!(modal_required(os, window, tray), !os && !window && !tray);
                }
            }
        }
    }
}
