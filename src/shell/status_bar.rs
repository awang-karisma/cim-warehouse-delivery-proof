//! What the status bar and the stopped-upload banner show, decided apart from
//! the views so each archive state can be tested: the segment of an archive,
//! the banner of a stopped upload and the targets of "Unggah sekarang".

use gpui_kit::KeyBinding;
use warehouse_delivery_proof::notice::{Notice, keys};
use warehouse_delivery_proof::upload_engine::{EngineError, UploadPassReport};

use super::UploadKind;

gpui_kit::actions!(
    status_bar,
    [
        /// Ctrl+U and the main click of "Unggah sekarang": every configured archive.
        UploadAll,
        /// The menu entry that uploads only Pengiriman.
        UploadCustomer,
        /// The menu entry that uploads only Penerimaan Barang.
        UploadSupplier,
    ]
);

/// Ctrl+U, bound in the main window.
pub(super) fn key_bindings() -> Vec<KeyBinding> {
    vec![KeyBinding::new(
        "ctrl-u",
        UploadAll,
        Some(super::page::KEY_CONTEXT),
    )]
}

/// The menu entry's action for one archive.
pub(super) fn action_for(kind: UploadKind) -> Box<dyn gpui_kit::Action> {
    match kind {
        UploadKind::Customer => Box::new(UploadCustomer),
        UploadKind::Supplier => Box::new(UploadSupplier),
    }
}

/// What one archive's segment shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Segment {
    /// Nothing is uploading and nothing is wrong.
    Idle,
    /// A pass is running; `progress` is photos done of total once the pass
    /// has found photos to upload.
    Uploading { progress: Option<(usize, usize)> },
    /// Uploads are stopped until staff fix a problem: the segment is red.
    Stopped,
}

impl Segment {
    /// A running pass wins: its progress is the news, and the banner keeps
    /// showing the problem until a pass succeeds.
    pub(super) fn new(running: bool, progress: Option<(usize, usize)>, stopped: bool) -> Self {
        if running {
            Self::Uploading { progress }
        } else if stopped {
            Self::Stopped
        } else {
            Self::Idle
        }
    }

    /// The progress bar's fill, in percent.
    pub(super) fn percent(self) -> Option<f32> {
        match self {
            Self::Uploading {
                progress: Some((done, total)),
            } if total > 0 => Some(done as f32 / total as f32 * 100.0),
            _ => None,
        }
    }
}

/// The button of a stopped-upload banner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fix {
    /// "Buka Pengaturan": the token, forum, folder or settings are wrong.
    OpenSettings,
    /// "Coba lagi": nothing in the settings to change.
    Retry,
}

impl Fix {
    pub(super) fn for_problem(problem: &Notice) -> Self {
        match problem.key {
            keys::ERROR_LEDGER => Self::Retry,
            _ => Self::OpenSettings,
        }
    }

    /// The catalog key of the button's label.
    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::OpenSettings => "banner-open-settings",
            Self::Retry => "banner-retry",
        }
    }
}

/// One red banner: which archive stopped, why, and the fix.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Banner {
    pub kind: UploadKind,
    pub problem: Notice,
    pub fix: Fix,
}

/// A banner for each archive whose uploads are stopped, Pengiriman first.
pub(super) fn banners(problems: &[Option<Notice>; 2]) -> Vec<Banner> {
    UploadKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let problem = problems[kind.index()].clone()?;
            Some(Banner {
                kind,
                fix: Fix::for_problem(&problem),
                problem,
            })
        })
        .collect()
}

/// The archives "Unggah sekarang" runs: the main click runs every configured
/// archive (`only` is `None`), a menu entry runs just its own.
pub(super) fn targets(only: Option<UploadKind>, configured: [bool; 2]) -> Vec<UploadKind> {
    UploadKind::ALL
        .into_iter()
        .filter(|kind| configured[kind.index()] && only.is_none_or(|only| only == *kind))
        .collect()
}

/// The archives that get a menu entry: one entry only makes sense next to
/// another, so there is none while a single archive is configured.
pub(super) fn menu_entries(configured: [bool; 2]) -> Vec<UploadKind> {
    let all = targets(None, configured);
    if all.len() > 1 { all } else { Vec::new() }
}

/// The line under an idle segment: the last pass's result. A staff problem
/// is in the banner instead.
pub(super) fn result_notice(result: &Result<UploadPassReport, EngineError>) -> Option<Notice> {
    match result {
        Ok(report) => Some(report.notice()),
        Err(error) if error.needs_staff() => None,
        Err(error) => Some(error.notice().clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(key: &'static str) -> Notice {
        Notice::new(key)
    }

    #[test]
    fn an_idle_archive_shows_idle() {
        assert_eq!(Segment::new(false, None, false), Segment::Idle);
        assert_eq!(Segment::Idle.percent(), None);
    }

    #[test]
    fn a_running_pass_shows_progress_once_photos_are_found() {
        assert_eq!(
            Segment::new(true, None, false),
            Segment::Uploading { progress: None }
        );
        let segment = Segment::new(true, Some((3, 10)), false);
        assert_eq!(
            segment,
            Segment::Uploading {
                progress: Some((3, 10))
            }
        );
        assert!((segment.percent().unwrap() - 30.0).abs() < 0.01);
    }

    #[test]
    fn a_stopped_archive_is_red_until_a_retry_runs() {
        assert_eq!(Segment::new(false, None, true), Segment::Stopped);
        assert_eq!(
            Segment::new(true, Some((1, 2)), true),
            Segment::Uploading {
                progress: Some((1, 2))
            }
        );
    }

    #[test]
    fn a_pass_with_nothing_to_upload_has_no_percent() {
        assert_eq!(Segment::new(true, Some((0, 0)), false).percent(), None);
    }

    #[test]
    fn settings_problems_offer_buka_pengaturan_and_others_coba_lagi() {
        for key in [
            keys::ERROR_UNAUTHORIZED,
            keys::ERROR_MISSING_PERMISSION,
            keys::ERROR_PROOF_FORUM_NOT_FOUND,
            keys::ERROR_PROOF_FOLDER_UNREADABLE,
            keys::ERROR_SETTINGS_MISSING,
            keys::ERROR_SETTINGS_INVALID,
            keys::ERROR_TOKEN_MISSING,
        ] {
            assert_eq!(Fix::for_problem(&problem(key)), Fix::OpenSettings, "{key}");
        }
        assert_eq!(Fix::for_problem(&problem(keys::ERROR_LEDGER)), Fix::Retry);
    }

    #[test]
    fn a_banner_per_stopped_archive_in_sidebar_order() {
        assert!(banners(&[None, None]).is_empty());
        let supplier = problem(keys::ERROR_MISSING_PERMISSION);
        assert_eq!(
            banners(&[None, Some(supplier.clone())]),
            [Banner {
                kind: UploadKind::Supplier,
                problem: supplier,
                fix: Fix::OpenSettings
            }]
        );
        let both = banners(&[
            Some(problem(keys::ERROR_UNAUTHORIZED)),
            Some(problem(keys::ERROR_LEDGER)),
        ]);
        assert_eq!(
            both.iter().map(|b| (b.kind, b.fix)).collect::<Vec<_>>(),
            [
                (UploadKind::Customer, Fix::OpenSettings),
                (UploadKind::Supplier, Fix::Retry)
            ]
        );
    }

    #[test]
    fn the_main_click_uploads_every_configured_archive() {
        assert_eq!(
            targets(None, [true, true]),
            [UploadKind::Customer, UploadKind::Supplier]
        );
        assert_eq!(targets(None, [true, false]), [UploadKind::Customer]);
    }

    #[test]
    fn a_menu_entry_uploads_only_its_archive() {
        assert_eq!(
            targets(Some(UploadKind::Supplier), [true, true]),
            [UploadKind::Supplier]
        );
        assert_eq!(
            targets(Some(UploadKind::Customer), [true, true]),
            [UploadKind::Customer]
        );
        assert!(targets(Some(UploadKind::Supplier), [true, false]).is_empty());
    }

    #[test]
    fn the_menu_lists_both_archives_only_when_both_are_configured() {
        assert_eq!(
            menu_entries([true, true]),
            [UploadKind::Customer, UploadKind::Supplier]
        );
        assert!(menu_entries([true, false]).is_empty());
    }

    #[test]
    fn ctrl_u_runs_the_main_click() {
        let bindings = key_bindings();
        assert_eq!(bindings.len(), 1);
        assert!(bindings[0].action().partial_eq(&UploadAll));
    }

    #[test]
    fn a_pass_result_is_a_line_unless_staff_must_act() {
        let report = UploadPassReport {
            uploaded_photos: 0,
            deliveries: 0,
            photo_errors: Vec::new(),
        };
        assert_eq!(
            result_notice(&Ok(report)).map(|n| n.key),
            Some(keys::UPLOAD_RESULT_NOTHING_PENDING)
        );
        let staff: EngineError = Notice::new(keys::ERROR_UNAUTHORIZED).into();
        assert_eq!(result_notice(&Err(staff)), None);
        let transient: EngineError = Notice::new(keys::ERROR_DISCORD_UNAVAILABLE).into();
        assert_eq!(
            result_notice(&Err(transient)).map(|n| n.key),
            Some(keys::ERROR_DISCORD_UNAVAILABLE)
        );
    }
}
