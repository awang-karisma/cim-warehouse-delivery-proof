//! The Foto Masuk page: scanning the Photo Intake Folder, the Held Photos
//! review, and an Organization Session's review as a list of Photo Review
//! Groups beside the selected group's editor. What a row says, its status
//! and which group is selected are in [`crate::photo_review`]; the organizer
//! operations are [`OrganizationSession`]'s. Thumbnails are made off the UI
//! thread by [`thumbnail::make`] and kept in memory for the session; a photo
//! opens full size and zoomable in [`PhotoPreview`] over the review.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::calendar::Date as PickedDate;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::date_picker::{DatePicker, DatePickerEvent, DatePickerState, DateTime};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, IndexPath, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use warehouse_delivery_proof::photo_organizer::{
    HeldPhoto, HoldReason, OrganizationSession, PhotoWarning, held_photos, known_customers,
    scan_intake,
};
use warehouse_delivery_proof::proof_forum::{CustomerPostId, discord::DiscordProofForum};
use warehouse_delivery_proof::settings::{
    PhotoIntakeSettings, Settings, database_path, settings_path,
};
use warehouse_delivery_proof::thumbnail::{self, ThumbnailQueue, ThumbnailState};
use warehouse_delivery_proof::upload_ledger::UploadLedger;

use crate::i18n::{self, Message};
use crate::photo_preview_view::{ClosePreview, PhotoPreview};
use crate::photo_review::{self, GroupRow, GroupStatus};
use crate::severity::Severity;
use crate::shell::Translate;

/// The group list's width, as in the chosen prototype.
const GROUP_LIST_WIDTH: f32 = 270.;
const TILE_WIDTH: f32 = 120.;
const TILE_HEIGHT: f32 = 90.;
/// Thumbnails made at once, each on a background thread.
const THUMBNAIL_JOBS: usize = 3;

type Pick = ComboboxState<SearchableVec<SharedString>>;

/// The selected group's pickers. Rebuilt when the selection or the session's
/// shape changes, so they always show that group.
struct GroupEditor {
    customer: Entity<Pick>,
    date: Entity<DatePickerState>,
    staff: Entity<Pick>,
    _subscriptions: Vec<Subscription>,
}

fn picker(
    items: Vec<String>,
    selected: Option<&str>,
    window: &mut Window,
    cx: &mut Context<PhotoOrganizerView>,
) -> Entity<Pick> {
    let index = selected
        .and_then(|selected| items.iter().position(|item| item == selected))
        .map(IndexPath::new);
    let items = SearchableVec::new(
        items
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    );
    cx.new(|cx| ComboboxState::new(items, index.into_iter().collect(), window, cx).searchable(true))
}

fn status_tag(status: GroupStatus, cx: &App) -> Tag {
    let tag = match status {
        GroupStatus::Ready => Tag::success(),
        GroupStatus::Warning => Tag::warning(),
        GroupStatus::Incomplete => Tag::danger(),
    };
    tag.small().child(cx.t(status.key()))
}

fn warning_key(warning: &PhotoWarning) -> &'static str {
    match warning {
        PhotoWarning::MissingDate => "intake-warning-missing-date",
        PhotoWarning::MissingTime => "intake-warning-missing-time",
        PhotoWarning::MetadataConflict => "intake-warning-conflict",
    }
}

fn organizer_forum(settings: &Settings) -> Result<DiscordProofForum, String> {
    let token = warehouse_delivery_proof::settings::stored_bot_token(
        &warehouse_delivery_proof::credentials::KeyringCredentialStore,
    )
    .map_err(|error| error.to_string())?;
    warehouse_delivery_proof::activity_log::redact(&token);
    Ok(DiscordProofForum::new(
        &token,
        &settings.server_id,
        &settings.proof_forum_id,
    ))
}

pub(crate) fn hold_reason_key(reason: &HoldReason) -> &'static str {
    match reason {
        HoldReason::MissingDate => "intake-reason-date",
        HoldReason::MetadataConflict => "intake-reason-conflict",
        HoldReason::UnknownCustomer => "intake-reason-customer",
        HoldReason::ManualHold => "intake-reason-manual",
    }
}

fn display_session_error(error: &str, cx: &mut Context<PhotoOrganizerView>) -> String {
    error
        .lines()
        .map(|line| {
            let key = match line {
                "Every group needs a Customer" => Some("intake-block-customer"),
                "Choose or create the Customer explicitly" => Some("intake-block-customer-choice"),
                "Every group needs a Delivery Date" => Some("intake-block-date"),
                "Invalid Customer" => Some("intake-block-invalid-customer"),
                "Review and confirm the Delivery Date for photos with warnings" => {
                    Some("intake-block-date-review")
                }
                "Groups for one Delivery have conflicting Responsible Staff" => {
                    Some("intake-block-staff")
                }
                "Selected Customer Post no longer exists"
                | "Linked Customer Post was not found in the Proof Forum" => {
                    Some("intake-block-post-missing")
                }
                "Customer Post is already linked to another Customer" => {
                    Some("intake-block-post-linked")
                }
                "An already linked Customer cannot be created as a new Customer" => {
                    Some("intake-block-already-linked")
                }
                "Choose an existing Post or explicitly create a new Customer" => {
                    Some("intake-block-post-choice")
                }
                "Customer Post candidates changed; review them again" => {
                    Some("intake-block-post-changed")
                }
                _ => None,
            };
            key.map_or_else(|| line.to_owned(), |key| cx.t(key).to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) struct PhotoOrganizerView {
    /// The Photo Intake settings, read again whenever Pengaturan saves.
    folders: Option<PhotoIntakeSettings>,
    settings_revision: u64,
    scanning: bool,
    folder_error: Option<Message>,
    review: Option<Result<OrganizationSession, Message>>,
    error: Option<String>,
    final_review: bool,
    held_notices: Vec<HeldPhoto>,
    duplicate_results: Vec<(PathBuf, PathBuf)>,
    held_menu: bool,
    held_selection: std::collections::HashSet<PathBuf>,
    busy: bool,
    final_summary: Option<Result<Vec<String>, String>>,
    final_reviewing: bool,
    confirming: bool,
    holding_start: bool,
    window: Option<gpui::AnyWindowHandle>,
    /// A new session arrived: select its first unready group on the next render.
    opening: bool,
    /// The selected group's index in the session.
    selected: usize,
    /// Picked photos of the selected group, by index.
    picked: BTreeSet<usize>,
    /// Bumped whenever the session's groups change shape, so the editor and
    /// the thumbnail order are rebuilt.
    shape: u64,
    editor: Option<GroupEditor>,
    editor_for: Option<(usize, u64)>,
    session_staff: Option<(Entity<Pick>, Subscription)>,
    session_staff_for: Option<u64>,
    /// Responsible Staff names used on earlier Deliveries.
    known_staff: Vec<String>,
    list_focus: FocusHandle,
    list_scroll: ScrollHandle,
    thumbnails: ThumbnailQueue<Arc<Image>>,
    /// The open photo preview, for the group and shape it was opened on.
    preview: Option<OpenPreview>,
}

struct OpenPreview {
    view: Entity<PhotoPreview>,
    group: usize,
    shape: u64,
    _subscription: Subscription,
}

impl PhotoOrganizerView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (folders, mut folder_error, review) = match Settings::load(&settings_path()) {
            Ok(settings) => {
                let review = UploadLedger::open(&database_path())
                    .map_err(|e| e.to_string())
                    .and_then(|ledger| OrganizationSession::load_draft(&settings, &ledger))
                    .map_err(|detail| Message::new("intake-session-error").arg("detail", detail));
                (Some(settings.photo_intake), None, review.transpose())
            }
            Err(error) => (None, Some(Message::from(error.notice())), None),
        };
        let held_notices =
            match UploadLedger::open(&database_path()).and_then(|ledger| held_photos(&ledger)) {
                Ok(held) => held,
                Err(error) => {
                    folder_error =
                        Some(Message::new("intake-session-error").arg("detail", error.to_string()));
                    Vec::new()
                }
            };
        let opening = matches!(&review, Some(Ok(_)));
        Self {
            folders,
            settings_revision: 0,
            scanning: false,
            folder_error,
            review,
            error: None,
            final_review: false,
            held_notices,
            duplicate_results: Vec::new(),
            held_menu: false,
            held_selection: Default::default(),
            busy: false,
            final_summary: None,
            final_reviewing: false,
            confirming: false,
            holding_start: false,
            window: None,
            opening,
            selected: 0,
            picked: BTreeSet::new(),
            shape: 0,
            editor: None,
            editor_for: None,
            session_staff: None,
            session_staff_for: None,
            known_staff: Vec::new(),
            list_focus: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            thumbnails: ThumbnailQueue::new(),
            preview: None,
        }
    }

    /// A new Organization Session is open: select its first group that isn't
    /// ready, forget the last session's thumbnails, and load the Responsible
    /// Staff names used before.
    fn open_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.opening = false;
        let Some(Ok(session)) = &self.review else {
            return;
        };
        let statuses: Vec<_> = (0..session.groups.len())
            .map(|index| photo_review::group_status(session, index))
            .collect();
        self.selected = photo_review::initial_selection(&statuses);
        self.picked.clear();
        self.shape += 1;
        self.thumbnails.clear();
        self.list_scroll.scroll_to_item(self.selected);
        // Focus the list once it is drawn, so the arrow keys work at once.
        let focus = self.list_focus.clone();
        window.on_next_frame(move |window, cx| window.focus(&focus, cx));
        cx.spawn(async move |this, cx| {
            let names = cx
                .background_executor()
                .spawn(async {
                    UploadLedger::open(&database_path())
                        .and_then(|ledger| ledger.known_names())
                        .map(|known| known.responsible_staff)
                })
                .await;
            this.update(cx, |view, cx| {
                if let Ok(names) = names {
                    view.known_staff = names;
                    view.shape += 1;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Opens the Held Photos review from Perlu Perhatian, with `photo`
    /// selected when it is in the Holding Folder. With an Organization
    /// Session open, its review (which lists the photos it holds) stays.
    pub fn open_held_review(&mut self, photo: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.busy || matches!(&self.review, Some(Ok(_))) {
            self.held_menu = false;
            cx.notify();
            return;
        }
        match UploadLedger::open(&database_path()).and_then(|ledger| held_photos(&ledger)) {
            Ok(held) => self.held_notices = held,
            Err(error) => {
                self.folder_error =
                    Some(Message::new("intake-session-error").arg("detail", error.to_string()));
            }
        }
        if let Some(photo) = photo
            && self
                .held_notices
                .iter()
                .any(|held| held.moved && held.path == photo)
        {
            self.held_selection.insert(photo);
        }
        self.held_menu = true;
        cx.notify();
    }

    fn save_draft(&mut self) {
        if self.error.is_some() {
            return;
        }
        if let Some(Ok(session)) = &self.review {
            let result = Settings::load(&settings_path())
                .map_err(|e| e.to_string())
                .and_then(|settings| {
                    UploadLedger::open(&database_path())
                        .map_err(|e| e.to_string())
                        .and_then(|ledger| session.save_draft(&settings, &ledger))
                });
            if let Err(error) = result {
                self.error = Some(error);
            }
        }
    }

    /// Pengaturan saved: read the Photo Intake folders again.
    fn reload_folders(&mut self) {
        match Settings::load(&settings_path()) {
            Ok(settings) => {
                self.folders = Some(settings.photo_intake);
                self.folder_error = None;
            }
            Err(error) => self.folder_error = Some(Message::from(error.notice())),
        }
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        self.scanning = true;
        self.review = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let review = cx
                .background_executor()
                .spawn(async {
                    let settings = Settings::load(&settings_path())
                        .map_err(|error| Message::from(error.notice()))?;
                    let customers = known_customers(&settings).map_err(|error| {
                        Message::new("intake-session-error").arg("detail", error.to_string())
                    })?;
                    let forum = organizer_forum(&settings).map_err(|detail| {
                        Message::new("intake-session-error").arg("detail", detail)
                    })?;
                    let review = scan_intake(&settings).map_err(|notice| Message::from(&notice))?;
                    review
                        .map(|review| {
                            let mut session = OrganizationSession::new(review, customers);
                            session
                                .refresh_catalog(&settings, &forum)
                                .map_err(|detail| {
                                    Message::new("intake-session-error").arg("detail", detail)
                                })?;
                            Ok(session)
                        })
                        .transpose()
                })
                .await;
            this.update(cx, |view, cx| {
                view.scanning = false;
                view.review = review.transpose();
                view.opening = matches!(&view.review, Some(Ok(_)));
                view.error = None;
                view.save_draft();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn held_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.busy || self.scanning || matches!(&self.review, Some(Ok(_)));
        let mut section = v_flex().gap_2().child(Label::new(cx.t("intake-held-menu")));
        if self.held_notices.is_empty() {
            if self.folder_error.is_none() {
                section = section.child(Label::new(cx.t("intake-held-empty")));
            }
            return section;
        }
        for (index, held) in self.held_notices.iter().enumerate() {
            let path = held.path.clone();
            let selected = self.held_selection.contains(&path);
            let text = format!(
                "{}: {} ({})",
                if selected { "☑" } else { "☐" },
                if held.moved { &held.path } else { &held.source }.display(),
                cx.t(hold_reason_key(&held.reason))
            );
            section = section.child(
                Button::new(("held-select", index))
                    .label(text)
                    .disabled(busy || !held.moved)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if !view.held_selection.remove(&path) {
                            view.held_selection.insert(path.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        section.child(
            Button::new("held-start")
                .label(cx.t("intake-held-start"))
                .disabled(busy || self.held_selection.is_empty())
                .on_click(cx.listener(|view, _, _, cx| {
                    let selected: Vec<_> = view.held_selection.iter().cloned().collect();
                    view.busy = true;
                    view.holding_start = true;
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let settings =
                                    Settings::load(&settings_path()).map_err(|e| e.to_string())?;
                                let ledger = UploadLedger::open(&database_path())
                                    .map_err(|e| e.to_string())?;
                                let mut session =
                                    OrganizationSession::from_held(&settings, &ledger, &selected)?;
                                let forum = organizer_forum(&settings)?;
                                session.refresh_catalog(&settings, &forum)?;
                                Ok::<_, String>(session)
                            })
                            .await;
                        this.update(cx, |view, cx| {
                            view.busy = false;
                            view.holding_start = false;
                            match result {
                                Ok(session) => {
                                    view.review = Some(Ok(session));
                                    view.opening = true;
                                    view.folder_error = None;
                                    view.error = None;
                                    view.held_selection.clear();
                                    view.held_menu = false;
                                    view.save_draft();
                                }
                                Err(error) => view.error = Some(error),
                            }
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                })),
        )
    }

    /// The scan button and what the last scan found, before a session opens.
    fn scan_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folder_configured = self
            .folders
            .as_ref()
            .is_some_and(|folders| folders.intake_folder.is_some());
        let status = if self.scanning {
            cx.t("intake-scanning")
        } else {
            match &self.review {
                Some(Ok(_)) => cx.t("intake-review-empty"),
                Some(Err(error)) => cx.message(error),
                None if !folder_configured => cx.t("intake-configure-folder-first"),
                None => cx.t("intake-ready-to-scan"),
            }
        };
        v_flex()
            .gap_2()
            .items_start()
            .child(
                Button::new("intake-scan")
                    .label(cx.t("intake-scan"))
                    .primary()
                    .loading(self.scanning)
                    .disabled(
                        self.scanning
                            || self.busy
                            || matches!(&self.review, Some(Ok(_)))
                            || !folder_configured,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.scan(cx))),
            )
            .child(Label::new(status))
    }

    fn session_steps(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_session = matches!(&self.review, Some(Ok(_)));
        let current = if self.final_review {
            2
        } else if has_session {
            1
        } else {
            0
        };
        let steps = [
            ("1", "intake-step-review"),
            ("2", "intake-step-resolve"),
            ("3", "intake-step-final"),
        ];
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(steps.into_iter().enumerate().map(|(index, (number, key))| {
                let active = index == current;
                let status = if active {
                    cx.t("intake-step-current")
                } else if index < current {
                    cx.t("intake-step-complete")
                } else {
                    cx.t("intake-step-upcoming")
                };
                let label = format!("{number}. {} · {status}", cx.t(key));
                let label = if active {
                    Label::new(label)
                } else {
                    Label::new(label).text_color(cx.theme().muted_foreground)
                };
                div()
                    .flex_1()
                    .min_w(px(150.))
                    .px_2()
                    .border_1()
                    .border_color(if active {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .child(label)
            }))
    }

    fn session_blockers(
        &self,
        session: &OrganizationSession,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut blockers = Vec::new();
        for (index, group) in session.groups.iter().enumerate() {
            if group.customer.is_none() {
                blockers.push(
                    cx.message(
                        &Message::new("intake-group-block-customer").arg("number", index + 1),
                    )
                    .to_string(),
                );
            }
            if group.date.is_none() {
                blockers.push(
                    cx.message(&Message::new("intake-group-block-date").arg("number", index + 1))
                        .to_string(),
                );
            }
        }
        blockers.extend(session.failures.iter().map(|failure| {
            cx.message(
                &Message::new("intake-group-block-failure")
                    .arg("path", failure.path.display().to_string())
                    .arg("detail", failure.error.clone()),
            )
            .to_string()
        }));

        let mut section = v_flex().gap_1();
        if blockers.is_empty() {
            return section.child(Label::new(cx.t("intake-no-obvious-blockers")));
        }
        section = section.child(
            Label::new(
                cx.message(&Message::new("intake-blockers-heading").arg("count", blockers.len())),
            )
            .text_color(cx.theme().warning),
        );
        for blocker in blockers {
            section = section.child(Label::new(format!("- {blocker}")));
        }
        section
    }

    /// Duplicates found, photos to be held and failed moves of the session.
    fn session_results(&self, session: &OrganizationSession, cx: &mut Context<Self>) -> Div {
        let mut section = v_flex().gap_1();
        if !session.duplicates.is_empty()
            || !session.held.is_empty()
            || !session.failures.is_empty()
        {
            section = section.child(Label::new(cx.t("intake-session-results-heading")));
            for duplicate in &session.duplicates {
                section = section.child(
                    Label::new(
                        cx.message(
                            &Message::new("intake-duplicate-result")
                                .arg("duplicate", duplicate.path.display().to_string())
                                .arg("retained", duplicate.retained.display().to_string()),
                        ),
                    )
                    .text_color(cx.theme().muted_foreground),
                );
            }
            for held in &session.held {
                section = section.child(
                    Label::new(format!(
                        "{}: {} ({})",
                        cx.t("intake-to-hold"),
                        held.photo.path.display(),
                        cx.t(hold_reason_key(&held.reason))
                    ))
                    .text_color(cx.theme().muted_foreground),
                );
            }
            for failure in &session.failures {
                section = section.child(
                    Label::new(format!(
                        "{}: {}: {}",
                        cx.t("intake-move-failure"),
                        failure.path.display(),
                        failure.error
                    ))
                    .text_color(cx.theme().danger),
                );
            }
        }
        section
    }

    /// The read-only summary before the photos move, with Confirm and Back.
    fn final_review_section(
        &self,
        session: &OrganizationSession,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut section = v_flex().gap_3();
        section = section
            .child(Label::new(cx.t("intake-final-summary-heading")))
            .child(Label::new(cx.t("intake-final-instruction")));
        match &self.final_summary {
            Some(Ok(lines)) => {
                for (index, line) in lines.iter().take(session.groups.len()).enumerate() {
                    section = section.child(Label::new(format!(
                        "{}: {}",
                        cx.message(&Message::new("intake-final-group").arg("number", index + 1),),
                        line
                    )));
                }
                let blockers = lines.iter().skip(session.groups.len());
                let mut blocker_section = v_flex().gap_1();
                let mut blocker_count = 0;
                for blocker in blockers {
                    blocker_count += 1;
                    blocker_section = blocker_section.child(
                        Label::new(display_session_error(blocker, cx))
                            .text_color(cx.theme().warning),
                    );
                }
                if blocker_count == 0 {
                    section = section.child(
                        Label::new(cx.t("intake-no-blockers"))
                            .text_color(cx.theme().muted_foreground),
                    );
                } else {
                    section = section.child(
                        Label::new(cx.message(
                            &Message::new("intake-blockers-heading").arg("count", blocker_count),
                        ))
                        .text_color(cx.theme().warning),
                    );
                    section = section.child(blocker_section);
                }
            }
            Some(Err(error)) => {
                section = section.child(
                    Label::new(display_session_error(error, cx)).text_color(cx.theme().danger),
                );
            }
            None => section = section.child(Label::new(cx.t("intake-final-reviewing"))),
        }
        if let Some(error) = &self.error {
            section = section
                .child(Label::new(display_session_error(error, cx)).text_color(cx.theme().danger));
        }
        let has_blockers = self.final_summary.as_ref().is_some_and(
            |summary| matches!(summary, Ok(lines) if lines.len() > session.groups.len()),
        );
        section = section.child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("intake-final-back")
                        .label(cx.t("intake-final-back"))
                        .outline()
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.final_review = false;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("intake-confirm-session")
                        .label(cx.t(if session.failures.is_empty() {
                            "intake-confirm-session"
                        } else {
                            "intake-retry-session"
                        }))
                        .primary()
                        .disabled(has_blockers)
                        .on_click(cx.listener(|view, _, _, cx| {
                            let Some(Ok(session)) = view.review.take() else {
                                return;
                            };
                            view.busy = true;
                            view.confirming = true;
                            cx.notify();
                            cx.spawn(async move |this, cx| {
                                let (session, outcome) = cx
                                    .background_executor()
                                    .spawn(async move {
                                        let mut session = session;
                                        let outcome = (|| {
                                            let settings = Settings::load(&settings_path())
                                                .map_err(|e| e.to_string())?;
                                            let mut ledger = UploadLedger::open(&database_path())
                                                .map_err(|e| e.to_string())?;
                                            let forum = organizer_forum(&settings)?;
                                            let result = session.confirm_with_forum(
                                                &settings,
                                                &mut ledger,
                                                &forum,
                                            )?;
                                            let held =
                                                held_photos(&ledger).map_err(|e| e.to_string())?;
                                            Ok::<_, String>((result, held))
                                        })();
                                        (session, outcome)
                                    })
                                    .await;
                                this.update(cx, |view, cx| {
                                    view.busy = false;
                                    view.confirming = false;
                                    match outcome {
                                        Ok((result, held)) => {
                                            view.duplicate_results = result
                                                .duplicates
                                                .into_iter()
                                                .map(|d| (d.path, d.retained))
                                                .collect();
                                            view.held_notices = held;
                                            let attention = !view.held_notices.is_empty()
                                                || !result.failures.is_empty();
                                            crate::shell::set_organizer_attention(attention, cx);
                                            if attention {
                                                let message = cx.t("intake-attention-notice");
                                                if let Some(window) = view.window {
                                                    let _ = cx.update_window(
                                                        window,
                                                        |_, window, cx| {
                                                            crate::shell::notify_attention(
                                                                &message, window, cx,
                                                            )
                                                        },
                                                    );
                                                }
                                            }
                                            if result.failures.is_empty() {
                                                view.final_review = false;
                                                view.review = None;
                                                view.error = None;
                                            } else {
                                                view.review = Some(Ok(session));
                                                view.error = Some(
                                                    result
                                                        .failures
                                                        .iter()
                                                        .map(|f| {
                                                            format!(
                                                                "{}: {}",
                                                                f.path.display(),
                                                                f.error
                                                            )
                                                        })
                                                        .collect::<Vec<_>>()
                                                        .join("\n"),
                                                );
                                            }
                                        }
                                        Err(error) => {
                                            view.review = Some(Ok(session));
                                            view.error = Some(error);
                                        }
                                    }
                                    cx.notify();
                                })
                                .ok();
                            })
                            .detach();
                        })),
                ),
        );
        section
    }

    /// Batalkan sesi and the way into the final review.
    fn session_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("intake-cancel-session")
                    .label(cx.t("intake-cancel-session"))
                    .outline()
                    .on_click(cx.listener(|view, _, _, cx| {
                        let session = view.review.take();
                        view.busy = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let settings = Settings::load(&settings_path())
                                        .map_err(|e| e.to_string())?;
                                    let ledger = UploadLedger::open(&database_path())
                                        .map_err(|e| e.to_string())?;
                                    OrganizationSession::cancel_draft(&settings, &ledger)
                                })
                                .await;
                            this.update(cx, |view, cx| {
                                view.busy = false;
                                match result {
                                    Ok(()) => {
                                        view.review = None;
                                        view.error = None;
                                        view.final_review = false;
                                        view.final_summary = None;
                                    }
                                    Err(error) => {
                                        view.review = session;
                                        view.error = Some(error);
                                    }
                                }
                                cx.notify();
                            })
                            .ok();
                        })
                        .detach();
                    })),
            )
            .child(
                Button::new("intake-final-review")
                    .label(cx.t("intake-final-review"))
                    .primary()
                    .on_click(cx.listener(|view, _, _, cx| {
                        let Some(Ok(session)) = view.review.take() else {
                            return;
                        };
                        view.busy = true;
                        view.final_reviewing = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let (session, summary) = cx
                                .background_executor()
                                .spawn(async move {
                                    let mut session = session;
                                    let result = (|| {
                                        let settings = Settings::load(&settings_path())
                                            .map_err(|e| e.to_string())?;
                                        let forum = organizer_forum(&settings)?;
                                        session.refresh_catalog(&settings, &forum)?;
                                        let ledger = UploadLedger::open(&database_path())
                                            .map_err(|e| e.to_string())?;
                                        session.final_review_summary(&ledger)
                                    })();
                                    (session, result)
                                })
                                .await;
                            this.update(cx, |view, cx| {
                                view.busy = false;
                                view.final_reviewing = false;
                                view.review = Some(Ok(session));
                                match summary {
                                    Ok(lines) => {
                                        view.final_summary = Some(Ok(lines));
                                        view.error = None;
                                        view.final_review = true;
                                        view.save_draft();
                                    }
                                    Err(error) => {
                                        view.final_summary = Some(Err(error.clone()));
                                        view.error = Some(error);
                                    }
                                }
                                cx.notify();
                            })
                            .ok();
                        })
                        .detach();
                    })),
            )
    }

    // ---- Operations on the selected group ---------------------------------

    /// Runs one organizer operation on the open session, keeps its error
    /// and saves the draft.
    fn edit(
        &mut self,
        cx: &mut Context<Self>,
        op: impl FnOnce(&mut OrganizationSession) -> Result<(), String>,
    ) -> bool {
        let Some(Ok(session)) = &mut self.review else {
            return false;
        };
        self.error = op(session).err();
        self.final_review = false;
        self.save_draft();
        cx.notify();
        self.error.is_none()
    }

    fn group_count(&self) -> usize {
        match &self.review {
            Some(Ok(session)) => session.groups.len(),
            _ => 0,
        }
    }

    /// The session's groups changed shape: rebuild the editor, keep the
    /// selection inside the list and forget picked photos.
    fn reshaped(&mut self, selected: usize) {
        self.selected = photo_review::clamp_selection(selected, self.group_count());
        self.picked.clear();
        self.shape += 1;
        self.list_scroll.scroll_to_item(self.selected);
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index != self.selected {
            self.selected = index;
            self.picked.clear();
            self.list_scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    fn toggle_photo(&mut self, photo: usize, cx: &mut Context<Self>) {
        if !self.picked.remove(&photo) {
            self.picked.insert(photo);
        }
        cx.notify();
    }

    /// Opens photo `photo` of the selected group full size, over the review.
    fn open_preview(&mut self, photo: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(session)) = &self.review else {
            return;
        };
        let Some(group) = session.groups.get(self.selected) else {
            return;
        };
        let photos: Vec<PathBuf> = group
            .photos
            .iter()
            .filter_map(|photo| self.photo_path(session, &photo.path))
            .collect();
        if photos.len() != group.photos.len() {
            return;
        }
        let view = cx.new(|cx| PhotoPreview::new(photos, photo, window, cx));
        let subscription =
            cx.subscribe_in(&view, window, |this, _, _: &ClosePreview, window, cx| {
                this.preview = None;
                window.focus(&this.list_focus, cx);
                cx.notify();
            });
        self.preview = Some(OpenPreview {
            view,
            group: self.selected,
            shape: self.shape,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Closes the preview once its group is no longer the one shown.
    fn drop_stale_preview(
        &mut self,
        in_session: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stale = self.preview.as_ref().is_some_and(|open| {
            !in_session || open.group != self.selected || open.shape != self.shape
        });
        if stale && let Some(open) = self.preview.take() {
            open.view.update(cx, |preview, _| preview.release(window));
        }
    }

    fn split_here(&mut self, cx: &mut Context<Self>) {
        let Some(at) = photo_review::split_point(&self.picked) else {
            return;
        };
        let group = self.selected;
        if self.edit(cx, |session| session.split(group, at)) {
            self.reshaped(photo_review::selection_after_split(group));
        }
    }

    fn merge_next(&mut self, cx: &mut Context<Self>) {
        let group = self.selected;
        if self.edit(cx, |session| session.merge(group)) {
            self.reshaped(photo_review::selection_after_merge(group));
        }
    }

    fn move_picked(&mut self, to: usize, cx: &mut Context<Self>) {
        let from = self.selected;
        let Some(Ok(session)) = &self.review else {
            return;
        };
        let emptied = session
            .groups
            .get(from)
            .is_some_and(|group| group.photos.len() == self.picked.len());
        let plan = photo_review::move_plan(&self.picked, from, to);
        let moved = self.edit(cx, |session| {
            plan.into_iter()
                .try_for_each(|(from, photo, to)| session.move_photo(from, photo, to))
        });
        let selected = if moved {
            photo_review::selection_after_move(from, to, emptied)
        } else {
            from
        };
        self.reshaped(selected);
    }

    fn hold_picked(&mut self, cx: &mut Context<Self>) {
        let plan = photo_review::hold_plan(&self.picked, self.selected);
        self.edit(cx, |session| {
            plan.into_iter()
                .try_for_each(|(group, photo)| session.hold_photo(group, photo))
        });
        self.reshaped(self.selected);
    }

    fn hold_selected_group(&mut self, cx: &mut Context<Self>) {
        let group = self.selected;
        self.edit(cx, |session| session.hold_group(group));
        self.reshaped(group);
    }

    /// Checks the Proof Forum for Posts of a similar name, then creates
    /// `name` as a new Customer for `group`.
    fn create_customer(&mut self, group: usize, name: String, cx: &mut Context<Self>) {
        let Some(Ok(session)) = self.review.take() else {
            return;
        };
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (session, result) = cx
                .background_executor()
                .spawn(async move {
                    let mut session = session;
                    let result = (|| {
                        let settings =
                            Settings::load(&settings_path()).map_err(|e| e.to_string())?;
                        let forum = organizer_forum(&settings)?;
                        session.refresh_catalog(&settings, &forum)
                    })();
                    (session, result)
                })
                .await;
            this.update(cx, |view, cx| {
                view.busy = false;
                view.review = Some(Ok(session));
                match result {
                    Ok(()) => {
                        view.edit(cx, |session| session.create_customer(group, &name));
                    }
                    Err(error) => view.error = Some(error),
                }
                view.reshaped(group);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Where photo `relative` of the session is on disk.
    fn photo_path(&self, session: &OrganizationSession, relative: &Path) -> Option<PathBuf> {
        let root = match session.holding_root() {
            Some(root) => root.to_owned(),
            None => self.folders.as_ref()?.intake_folder.clone()?,
        };
        Some(root.join(relative))
    }

    /// Asks for the selected group's thumbnails first, then the others'.
    fn want_thumbnails(&mut self) {
        let Some(Ok(session)) = &self.review else {
            return;
        };
        let selected = self.selected;
        let order = session
            .groups
            .get(selected)
            .into_iter()
            .chain(
                session
                    .groups
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index != selected)
                    .map(|(_, group)| group),
            )
            .flat_map(|group| &group.photos)
            .filter_map(|photo| self.photo_path(session, &photo.path))
            .collect::<Vec<_>>();
        self.thumbnails.want(order);
    }

    /// Starts making thumbnails, a few at a time, each shown once it's ready.
    fn pump_thumbnails(&mut self, cx: &mut Context<Self>) {
        while let Some((path, generation)) = self.thumbnails.next(THUMBNAIL_JOBS) {
            cx.spawn(async move |this, cx| {
                let source = path.clone();
                let made = cx
                    .background_executor()
                    .spawn(async move { thumbnail::make(&source, thumbnail::THUMBNAIL_SIDE).ok() })
                    .await;
                this.update(cx, |view, cx| {
                    let image =
                        made.map(|jpeg| Arc::new(Image::from_bytes(ImageFormat::Jpeg, jpeg)));
                    view.thumbnails.finish(path, generation, image);
                    view.pump_thumbnails(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    // ---- Pickers -----------------------------------------------------------

    /// Responsible Staff names to offer: those used before and those in this
    /// session, each once.
    fn staff_names(&self, session: &OrganizationSession) -> Vec<String> {
        let mut names: Vec<String> = self
            .known_staff
            .iter()
            .cloned()
            .chain(session.session_staff.clone())
            .chain(
                session
                    .groups
                    .iter()
                    .filter_map(|group| group.staff_override.clone()),
            )
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }

    fn ensure_pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(session)) = &self.review else {
            self.editor = None;
            self.editor_for = None;
            self.session_staff = None;
            self.session_staff_for = None;
            return;
        };
        if self.session_staff_for != Some(self.shape) {
            let names = self.staff_names(session);
            let state = picker(names, session.session_staff.as_deref(), window, cx);
            let subscription = cx.subscribe(&state, |view, _, event: &ComboboxEvent<_>, cx| {
                if let ComboboxEvent::Change(values) = event {
                    let staff = values.first().map(|value| value.to_string());
                    view.edit(cx, |session| {
                        session.set_session_staff(staff);
                        Ok(())
                    });
                }
            });
            self.session_staff = Some((state, subscription));
            self.session_staff_for = Some(self.shape);
        }
        let key = (self.selected, self.shape);
        if self.editor_for == Some(key) {
            return;
        }
        let Some(Ok(session)) = &self.review else {
            return;
        };
        let Some(group) = session.groups.get(self.selected) else {
            self.editor = None;
            return;
        };
        let index = self.selected;
        let customer = picker(
            session.customers.clone(),
            group.customer.as_deref(),
            window,
            cx,
        );
        let staff = picker(
            self.staff_names(session),
            group
                .staff_override
                .as_deref()
                .or(session.session_staff.as_deref()),
            window,
            cx,
        );
        let date = cx.new(|cx| DatePickerState::new(window, cx).date_format("%d/%m/%Y"));
        if let Some(day) = group.date {
            date.update(cx, |state, cx| {
                state.set_date(PickedDate::Single(Some(day)), window, cx)
            });
        }
        let subscriptions = vec![
            cx.subscribe(&customer, move |view, _, event: &ComboboxEvent<_>, cx| {
                if let ComboboxEvent::Change(values) = event
                    && let Some(name) = values.first()
                {
                    let name = name.to_string();
                    view.edit(cx, |session| session.select_customer(index, &name));
                }
            }),
            cx.subscribe(&staff, move |view, _, event: &ComboboxEvent<_>, cx| {
                if let ComboboxEvent::Change(values) = event {
                    let staff = values.first().map(|value| value.to_string());
                    view.edit(cx, |session| session.set_staff_override(index, staff));
                }
            }),
            cx.subscribe(&date, move |view, _, event: &DatePickerEvent, cx| {
                let DatePickerEvent::Change(DateTime::Single(Some(picked))) = event else {
                    return;
                };
                let day = picked.date();
                view.edit(cx, |session| session.confirm_date(index, day));
            }),
        ];
        self.editor = Some(GroupEditor {
            customer,
            date,
            staff,
            _subscriptions: subscriptions,
        });
        self.editor_for = Some(key);
        self.want_thumbnails();
        self.pump_thumbnails(cx);
    }

    // ---- Layout A: the group list beside the editor ------------------------

    fn row_details(row: &GroupRow, cx: &App) -> String {
        let date = row.date.map_or_else(
            || cx.t("intake-no-date").to_string(),
            |date| {
                cx.message(&i18n::date_message(date, &cx.t(i18n::month_key(date))))
                    .to_string()
            },
        );
        let photos = cx.message(&Message::new("intake-photo-count").arg("count", row.photos));
        let staff = row
            .staff
            .clone()
            .unwrap_or_else(|| cx.t("intake-no-staff").to_string());
        format!("{date} · {photos} · {staff}")
    }

    fn customer_text(row: &GroupRow, cx: &App) -> String {
        row.customer
            .clone()
            .unwrap_or_else(|| cx.t("intake-no-customer").to_string())
    }

    fn group_list(
        &self,
        rows: &[GroupRow],
        session: &OrganizationSession,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (border, accent, muted) = (theme.border, theme.accent, theme.muted_foreground);
        let items: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                v_flex()
                    .id(("intake-group", index))
                    .gap_1()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .cursor_pointer()
                    .when(index == self.selected, |row| row.bg(accent))
                    .hover(|row| row.bg(accent))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        window.focus(&view.list_focus, cx);
                        view.select(index, cx);
                    }))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Label::new(cx.message(
                                    &Message::new("intake-group-number").arg("number", row.number),
                                ))
                                .font_semibold(),
                            )
                            .children(row.times.map(|times| {
                                Label::new(photo_review::time_range(times))
                                    .text_xs()
                                    .text_color(muted)
                            }))
                            .child(div().flex_1())
                            .child(status_tag(row.status, cx)),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_sm()
                            .child(Self::customer_text(row, cx)),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(Self::row_details(row, cx)),
                    )
                    .into_any_element()
            })
            .collect();
        let summary = v_flex()
            .gap_2()
            .child(self.session_blockers(session, cx))
            .child(self.session_results(session, cx));
        v_flex()
            .w(px(GROUP_LIST_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(border)
            .child(
                div().px_3().py_2().border_b_1().border_color(border).child(
                    Label::new(
                        cx.message(&Message::new("intake-groups-heading").arg("count", rows.len())),
                    )
                    .font_semibold(),
                ),
            )
            .child(
                div()
                    .id("intake-group-list")
                    .key_context("IntakeGroupList")
                    .track_focus(&self.list_focus)
                    .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| {
                        let delta = match event.keystroke.key.as_str() {
                            "up" => -1,
                            "down" => 1,
                            _ => return,
                        };
                        let next =
                            photo_review::step_selection(view.selected, view.group_count(), delta);
                        view.select(next, cx);
                        cx.stop_propagation();
                    }))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .children(items),
            )
            .child(
                div()
                    .id("intake-session-summary")
                    .max_h(px(150.))
                    .overflow_y_scroll()
                    .p_3()
                    .border_t_1()
                    .border_color(border)
                    .text_sm()
                    .child(summary),
            )
    }

    fn tile(
        &self,
        index: usize,
        photo: &warehouse_delivery_proof::photo_organizer::ReviewPhoto,
        path: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picked = self.picked.contains(&index);
        let theme = cx.theme();
        let (primary, muted_bg, muted) = (theme.primary, theme.muted, theme.muted_foreground);
        let state = path
            .as_deref()
            .map_or(ThumbnailState::Failed, |path| self.thumbnails.get(path));
        let picture = match state {
            ThumbnailState::Ready(image) => img(image.clone())
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            ThumbnailState::Pending => div().size_full().bg(muted_bg).into_any_element(),
            ThumbnailState::Failed => v_flex()
                .size_full()
                .bg(muted_bg)
                .items_center()
                .justify_center()
                .gap_1()
                .child(Icon::new(IconName::TriangleAlert).text_color(muted))
                .child(
                    Label::new(cx.t("intake-thumbnail-failed"))
                        .text_xs()
                        .text_color(muted),
                )
                .into_any_element(),
        };
        let mut tooltip = vec![photo.path.display().to_string()];
        if let Some(timestamp) = photo.timestamp {
            tooltip.push(
                cx.message(
                    &Message::new("intake-candidate-time").arg("time", timestamp.to_string()),
                )
                .to_string(),
            );
        }
        tooltip.extend(
            photo
                .warnings
                .iter()
                .map(|w| cx.t(warning_key(w)).to_string()),
        );
        if let Some(gps) = &photo.gps {
            tooltip.push(format!("{}: {gps}", cx.t("intake-gps-evidence")));
        }
        let tooltip = SharedString::from(tooltip.join("\n"));
        let caption = photo
            .timestamp
            .map(|t| photo_review::clock(t.time()))
            .unwrap_or_default();
        div()
            .id(("intake-photo", index))
            .relative()
            .w(px(TILE_WIDTH))
            .h(px(TILE_HEIGHT))
            .flex_shrink_0()
            .rounded_md()
            .overflow_hidden()
            .border_2()
            .border_color(if picked { primary } else { transparent_black() })
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                // A double-click's first click toggled the photo; its second
                // undoes that and opens the preview instead.
                view.toggle_photo(index, cx);
                if event.click_count() >= 2 {
                    view.open_preview(index, window, cx);
                }
            }))
            .child(picture)
            .when(!caption.is_empty(), |tile| {
                tile.child(
                    div()
                        .absolute()
                        .bottom_1()
                        .right_1()
                        .px_1()
                        .rounded_sm()
                        .bg(hsla(0., 0., 0., 0.55))
                        .text_xs()
                        .text_color(white())
                        .child(caption),
                )
            })
            .when(!photo.warnings.is_empty(), |tile| {
                tile.child(
                    div()
                        .absolute()
                        .top_1()
                        .right_1()
                        .child(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning)),
                )
            })
            .child(
                div().absolute().top_1().left_1().child(
                    Checkbox::new(("intake-pick", index))
                        .checked(picked)
                        .on_click(cx.listener(move |view, _, _, cx| view.toggle_photo(index, cx))),
                ),
            )
            .when(path.is_some(), |tile| {
                tile.child(
                    div().absolute().bottom_1().left_1().child(
                        Button::new(("intake-preview", index))
                            .xsmall()
                            .icon(Icon::new(IconName::Search))
                            .tooltip(cx.t("preview-open"))
                            .on_click(cx.listener(move |view, _, window, cx| {
                                cx.stop_propagation();
                                view.open_preview(index, window, cx);
                            })),
                    ),
                )
            })
            .into_any_element()
    }

    fn field(label: SharedString, width: f32, child: impl IntoElement) -> Div {
        v_flex()
            .gap_1()
            .w(px(width))
            .flex_shrink_0()
            .child(Label::new(label).text_xs())
            .child(child)
    }

    fn group_editor(
        &self,
        rows: &[GroupRow],
        session: &OrganizationSession,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut editor = v_flex().flex_1().min_w_0().h_full().gap_3().p_4();
        let (Some(row), Some(group), Some(pickers)) = (
            rows.get(self.selected),
            session.groups.get(self.selected),
            self.editor.as_ref(),
        ) else {
            return editor;
        };
        let index = self.selected;
        let mut title = vec![
            cx.message(&Message::new("intake-group-number").arg("number", row.number))
                .to_string(),
        ];
        title.extend(row.times.map(photo_review::time_range));
        title.push(row.date.map_or_else(
            || cx.t("intake-no-date").to_string(),
            |date| {
                cx.message(&i18n::date_message(date, &cx.t(i18n::month_key(date))))
                    .to_string()
            },
        ));
        title.push(
            cx.message(&Message::new("intake-photo-count").arg("count", row.photos))
                .to_string(),
        );
        editor = editor.child(
            h_flex()
                .gap_3()
                .items_center()
                .child(Label::new(title.join(" · ")).text_lg().font_semibold())
                .child(status_tag(row.status, cx)),
        );

        let view = cx.entity().downgrade();
        let customer_state = pickers.customer.clone();
        let customers = session.customers.clone();
        let create_label = cx.t("intake-customer-create-label");
        let customer = Combobox::new(&pickers.customer)
            .small()
            .placeholder(cx.t("intake-customer-placeholder"))
            .search_placeholder(cx.t("intake-customer-search"))
            // The footer renders while the picker is being updated, so the
            // typed name is read only when the button is clicked.
            .footer(move |_, _| {
                let view = view.clone();
                let state = customer_state.clone();
                let customers = customers.clone();
                Button::new("intake-create-customer")
                    .ghost()
                    .small()
                    .w_full()
                    .icon(Icon::new(IconName::Plus))
                    .label(create_label.clone())
                    .on_click(move |_, _, cx| {
                        let name = state.read(cx).query(cx).trim().to_owned();
                        if name.is_empty() {
                            return;
                        }
                        view.update(cx, |view, cx| {
                            if customers.contains(&name) {
                                view.edit(cx, |session| session.select_customer(index, &name));
                                view.shape += 1;
                            } else {
                                view.create_customer(index, name, cx);
                            }
                        })
                        .ok();
                    })
                    .into_any_element()
            });
        let view = cx.entity().downgrade();
        let staff_state = pickers.staff.clone();
        let add_label = cx.t("intake-staff-add-label");
        let staff = Combobox::new(&pickers.staff)
            .small()
            .cleanable(true)
            .placeholder(cx.t("intake-staff-placeholder"))
            .search_placeholder(cx.t("intake-staff-search"))
            .menu_width(px(320.))
            .footer(move |_, _| {
                let view = view.clone();
                let state = staff_state.clone();
                Button::new("intake-add-staff")
                    .ghost()
                    .small()
                    .w_full()
                    .icon(Icon::new(IconName::Plus))
                    .label(add_label.clone())
                    .on_click(move |_, _, cx| {
                        let name = state.read(cx).query(cx).trim().to_owned();
                        if name.is_empty() {
                            return;
                        }
                        view.update(cx, |view, cx| {
                            view.edit(cx, |session| session.set_staff_override(index, Some(name)));
                            view.shape += 1;
                        })
                        .ok();
                    })
                    .into_any_element()
            });
        editor = editor.child(
            h_flex()
                .gap_3()
                .flex_wrap()
                .child(Self::field(cx.t("intake-field-customer"), 380., customer))
                .child(Self::field(
                    cx.t("intake-field-date"),
                    170.,
                    DatePicker::new(&pickers.date)
                        .small()
                        .placeholder(cx.t("intake-date-placeholder")),
                ))
                .child(Self::field(cx.t("intake-field-staff"), 220., staff)),
        );

        // Similar names and Customer Posts that need an explicit choice.
        if let Some(name) = &group.customer {
            let similar: Vec<_> = session
                .similar_customers(name)
                .into_iter()
                .filter(|other| other != name)
                .collect();
            if !similar.is_empty() {
                editor = editor.child(Alert::warning(
                    "intake-similar",
                    format!("{}: {}", cx.t("intake-similar"), similar.join(", ")),
                ));
            }
            let alike = session.similar_customers(name);
            let posts: Vec<_> = session
                .catalog_posts()
                .iter()
                .filter(|post| post.title == *name || alike.contains(&post.title))
                .cloned()
                .collect();
            if !posts.is_empty() {
                let mut links = h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .child(Label::new(cx.t("intake-group-posts")).text_sm());
                for post in posts {
                    let id = post.id.clone();
                    links = links.child(
                        Button::new(SharedString::from(format!("intake-link-post-{id}")))
                            .small()
                            .outline()
                            .label(format!(
                                "{}: {} ({})",
                                cx.t("intake-link-post"),
                                post.title,
                                post.id
                            ))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                let id = CustomerPostId(id.clone());
                                view.edit(cx, |session| session.link_post(index, &id));
                                view.shape += 1;
                            })),
                    );
                }
                editor = editor.child(links);
            }
        }

        // Photo warnings: the date must be confirmed for them.
        let mut warnings: Vec<(&'static str, usize)> = Vec::new();
        for photo in &group.photos {
            for warning in &photo.warnings {
                let key = warning_key(warning);
                match warnings.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, count)) => *count += 1,
                    None => warnings.push((key, 1)),
                }
            }
        }
        if !warnings.is_empty() {
            let text = warnings
                .iter()
                .map(|(key, count)| {
                    cx.message(
                        &Message::new("intake-warning-count")
                            .arg("count", *count)
                            .arg("warning", cx.t(key).to_string()),
                    )
                    .to_string()
                })
                .collect::<Vec<_>>()
                .join("\n");
            let needs_review = session.date_needs_review(index);
            let date = group.date;
            editor = editor.child(
                v_flex()
                    .gap_2()
                    .child(
                        Alert::warning("intake-photo-warnings", text)
                            .title(cx.t("intake-warning-title")),
                    )
                    .when(needs_review && date.is_some(), |column| {
                        column.child(
                            h_flex().child(
                                Button::new("intake-date-confirm")
                                    .small()
                                    .outline()
                                    .label(cx.t("intake-date-confirm"))
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        if let Some(date) = date {
                                            view.edit(cx, |session| {
                                                session.confirm_date(index, date)
                                            });
                                        }
                                    })),
                            ),
                        )
                    }),
            );
        }

        // The toolbar.
        let picked = self.picked.len();
        let photos = group.photos.len();
        let targets: Vec<(usize, String)> = rows
            .iter()
            .enumerate()
            .filter(|(target, _)| *target != index)
            .map(|(target, row)| {
                (
                    target,
                    cx.message(
                        &Message::new("intake-move-target")
                            .arg("number", row.number)
                            .arg("customer", Self::customer_text(row, cx)),
                    )
                    .to_string(),
                )
            })
            .collect();
        let me = cx.entity();
        editor = editor.child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .items_center()
                .child(
                    Button::new("intake-select-all")
                        .small()
                        .outline()
                        .label(cx.t("intake-select-all"))
                        .disabled(picked == photos)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.picked = (0..photos).collect();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("intake-select-none")
                        .small()
                        .outline()
                        .label(cx.t("intake-select-none"))
                        .disabled(picked == 0)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.picked.clear();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("intake-split-here")
                        .small()
                        .outline()
                        .label(cx.t("intake-split-here"))
                        .tooltip(cx.t("intake-split-tooltip"))
                        .disabled(photo_review::split_point(&self.picked).is_none())
                        .on_click(cx.listener(|view, _, _, cx| view.split_here(cx))),
                )
                .child(
                    Button::new("intake-move")
                        .small()
                        .primary()
                        .label(cx.t("intake-move-menu"))
                        .dropdown_caret(true)
                        .disabled(picked == 0 || targets.is_empty())
                        .dropdown_menu(move |mut menu, _, _| {
                            for (target, label) in targets.clone() {
                                let me = me.clone();
                                menu = menu.item(PopupMenuItem::new(label).on_click(
                                    move |_, _, cx| {
                                        me.update(cx, |view, cx| view.move_picked(target, cx))
                                    },
                                ));
                            }
                            menu
                        }),
                )
                .child(
                    Button::new("intake-merge")
                        .small()
                        .outline()
                        .label(cx.t("intake-merge"))
                        .disabled(index + 1 >= rows.len())
                        .on_click(cx.listener(|view, _, _, cx| view.merge_next(cx))),
                )
                .child(
                    Button::new("intake-hold-picked")
                        .small()
                        .outline()
                        .label(cx.t("intake-hold-picked"))
                        .disabled(picked == 0)
                        .on_click(cx.listener(|view, _, _, cx| view.hold_picked(cx))),
                )
                .child(
                    Button::new("intake-hold-group")
                        .small()
                        .outline()
                        .label(cx.t("intake-hold-group"))
                        .on_click(cx.listener(|view, _, _, cx| view.hold_selected_group(cx))),
                )
                .child(
                    Label::new(
                        cx.message(&Message::new("intake-picked-count").arg("count", picked)),
                    )
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
                ),
        );

        let tiles: Vec<AnyElement> = group
            .photos
            .iter()
            .enumerate()
            .map(|(photo_index, photo)| {
                let path = self.photo_path(session, &photo.path);
                self.tile(photo_index, photo, path, cx)
            })
            .collect();
        editor.child(
            div()
                .id("intake-photo-grid")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(h_flex().flex_wrap().gap_2().children(tiles)),
        )
    }

    /// The open session: steps on top, the list beside the editor (or the
    /// final review), and the session's own controls at the bottom.
    fn review_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(Ok(session)) = &self.review else {
            return div().into_any_element();
        };
        let border = cx.theme().border;
        let rows = photo_review::group_rows(session);
        let body = if self.final_review {
            div()
                .id("intake-final")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .child(self.final_review_section(session, cx))
                .into_any_element()
        } else {
            h_flex()
                .flex_1()
                .min_h_0()
                .child(self.group_list(&rows, session, cx))
                .child(self.group_editor(&rows, session, cx))
                .into_any_element()
        };
        let session_staff = self.session_staff.as_ref().map(|(state, _)| {
            let view = cx.entity().downgrade();
            let typed = state.clone();
            let add_label = cx.t("intake-staff-add-label");
            h_flex()
                .gap_2()
                .items_center()
                .child(Label::new(cx.t("intake-session-staff-label")).text_sm())
                .child(
                    div().w(px(220.)).child(
                        Combobox::new(state)
                            .small()
                            .cleanable(true)
                            .placeholder(cx.t("intake-staff-placeholder"))
                            .search_placeholder(cx.t("intake-staff-search"))
                            .menu_width(px(320.))
                            .footer(move |_, _| {
                                let view = view.clone();
                                let typed = typed.clone();
                                Button::new("intake-add-session-staff")
                                    .ghost()
                                    .small()
                                    .w_full()
                                    .icon(Icon::new(IconName::Plus))
                                    .label(add_label.clone())
                                    .on_click(move |_, _, cx| {
                                        let name = typed.read(cx).query(cx).trim().to_owned();
                                        if name.is_empty() {
                                            return;
                                        }
                                        view.update(cx, |view, cx| {
                                            view.edit(cx, |session| {
                                                session.set_session_staff(Some(name));
                                                Ok(())
                                            });
                                            view.shape += 1;
                                        })
                                        .ok();
                                    })
                                    .into_any_element()
                            }),
                    ),
                )
        });
        let footer = h_flex()
            .gap_3()
            .px_4()
            .py_2()
            .items_center()
            .border_t_1()
            .border_color(border)
            .children(session_staff.filter(|_| !self.final_review))
            .child(div().flex_1())
            .when(!self.final_review, |footer| {
                footer.child(self.session_buttons(cx))
            });
        v_flex()
            .size_full()
            .child(body)
            .children(
                self.error
                    .as_ref()
                    .filter(|_| !self.final_review)
                    .map(|error| {
                        div().px_4().py_1().child(
                            Label::new(display_session_error(error, cx))
                                .text_color(Severity::Error.color(cx)),
                        )
                    }),
            )
            .child(footer)
            .into_any_element()
    }

    /// The page's top bar: the Foto Masuk and Foto Ditahan switch.
    fn mode_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.busy || self.scanning || matches!(&self.review, Some(Ok(_)));
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("intake-mode")
                    .label(cx.t("intake-new-menu"))
                    .when(!self.held_menu, |button| button.primary())
                    .when(self.held_menu, |button| button.outline())
                    .disabled(busy && self.held_menu)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.held_menu = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("held-mode")
                    .label(cx.t("intake-held-menu"))
                    .when(self.held_menu, |button| button.primary())
                    .when(!self.held_menu, |button| button.outline())
                    .disabled(busy && !self.held_menu)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.held_menu = true;
                        cx.notify();
                    })),
            )
    }
}

impl Render for PhotoOrganizerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.window.is_none() {
            self.window = Some(window.window_handle());
        }
        let revision = crate::settings_view::revision(cx);
        if revision != self.settings_revision {
            self.settings_revision = revision;
            self.reload_folders();
        }
        if self.opening {
            self.open_review(window, cx);
        }
        self.ensure_pickers(window, cx);
        let in_session = !self.held_menu
            && matches!(&self.review, Some(Ok(session))
                if !session.groups.is_empty() || self.final_review);
        self.drop_stale_preview(in_session && !self.busy && !self.final_review, window, cx);
        let border = cx.theme().border;
        let notices =
            v_flex()
                .gap_1()
                .children(self.duplicate_results.iter().map(|(duplicate, retained)| {
                    Label::new(
                        cx.message(
                            &Message::new("intake-duplicate-result")
                                .arg("duplicate", duplicate.display().to_string())
                                .arg("retained", retained.display().to_string()),
                        ),
                    )
                }))
                .children(self.folder_error.as_ref().map(|error| {
                    Label::new(cx.message(error)).text_color(Severity::Error.color(cx))
                }));
        let header = v_flex()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(border)
            .child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .child(Label::new(cx.t("intake-heading")).text_lg().font_semibold())
                    .child(self.mode_buttons(cx))
                    .when(!self.held_menu, |row| {
                        row.child(div().flex_1().min_w_0().child(self.session_steps(cx)))
                    }),
            )
            .child(notices);
        let body = if self.busy {
            let status = if self.confirming {
                cx.t("intake-confirming")
            } else if self.final_reviewing {
                cx.t("intake-final-reviewing")
            } else {
                cx.t("intake-session-busy")
            };
            div().p_6().child(Label::new(status)).into_any_element()
        } else if in_session {
            self.review_page(cx)
        } else {
            let content = if self.held_menu {
                v_flex()
                    .gap_3()
                    .child(self.held_section(cx))
                    .children(self.error.as_ref().map(|error| {
                        Label::new(display_session_error(error, cx))
                            .text_color(Severity::Error.color(cx))
                    }))
            } else {
                v_flex()
                    .gap_3()
                    .child(self.scan_section(cx))
                    .children(
                        self.review
                            .as_ref()
                            .and_then(|review| review.as_ref().ok())
                            .map(|session| self.session_results(session, cx)),
                    )
                    .when(matches!(&self.review, Some(Ok(_))), |column| {
                        column.child(self.session_buttons(cx))
                    })
            };
            div()
                .id("intake-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_6()
                .child(content)
                .into_any_element()
        };
        v_flex()
            .size_full()
            .relative()
            .child(header)
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .when_some(self.preview.as_ref(), |page, open| {
                page.child(div().absolute().inset_0().child(open.view.clone()))
            })
    }
}
