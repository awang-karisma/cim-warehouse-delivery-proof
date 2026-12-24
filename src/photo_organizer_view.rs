use std::path::PathBuf;

use gpui::PathPromptOptions;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use warehouse_delivery_proof::photo_organizer::{
    HeldPhoto, HoldReason, OrganizationSession, PhotoWarning, held_photos, known_customers,
    scan_intake, validate_folders,
};
use warehouse_delivery_proof::proof_forum::{CustomerPostId, discord::DiscordProofForum};
use warehouse_delivery_proof::settings::{
    PhotoIntakeSettings, Settings, database_path, settings_path,
};
use warehouse_delivery_proof::upload_ledger::UploadLedger;

use crate::i18n::Message;
use crate::shell::Translate;

const PHOTO_ROW_HEIGHT: f32 = 32.;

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

#[derive(Clone, Copy)]
struct Folder {
    label: &'static str,
    field: fn(&mut PhotoIntakeSettings) -> &mut Option<PathBuf>,
}

impl Folder {
    const ALL: [Self; 3] = [
        Self {
            label: "intake-folder",
            field: |folders| &mut folders.intake_folder,
        },
        Self {
            label: "intake-duplicates-folder",
            field: |folders| &mut folders.duplicates_folder,
        },
        Self {
            label: "intake-holding-folder",
            field: |folders| &mut folders.holding_folder,
        },
    ];
}

pub(crate) struct PhotoOrganizerView {
    folders: Option<PhotoIntakeSettings>,
    picking: bool,
    scanning: bool,
    folder_error: Option<Message>,
    review: Option<Result<OrganizationSession, Message>>,
    customer_input: Option<Entity<InputState>>,
    date_input: Option<Entity<InputState>>,
    staff_input: Option<Entity<InputState>>,
    error: Option<String>,
    final_review: bool,
    checked_customer: String,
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
}

impl PhotoOrganizerView {
    pub fn new() -> Self {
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
        Self {
            folders,
            picking: false,
            scanning: false,
            folder_error,
            review,
            customer_input: None,
            date_input: None,
            staff_input: None,
            error: None,
            final_review: false,
            checked_customer: String::new(),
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
        }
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

    fn pick_folder(&mut self, folder: Folder, cx: &mut Context<Self>) {
        self.picking = true;
        self.folder_error = None;
        cx.notify();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.t(folder.label)),
        });
        cx.spawn(async move |this, cx| {
            let selection = receiver.await;
            this.update(cx, |view, cx| {
                view.picking = false;
                match selection {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            view.save_folder(folder, Some(path));
                        }
                    }
                    Ok(Err(error)) => {
                        view.folder_error = Some(
                            Message::new("intake-picker-error").arg("detail", error.to_string()),
                        );
                    }
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_folder(&mut self, folder: Folder, selection: Option<PathBuf>) {
        let path = settings_path();
        let result = (|| {
            let mut settings =
                Settings::load(&path).map_err(|error| Message::from(error.notice()))?;
            *(folder.field)(&mut settings.photo_intake) = selection;
            validate_folders(&settings).map_err(|notice| Message::from(&notice))?;
            settings
                .save(&path)
                .map_err(|detail| Message::new("intake-save-error").arg("detail", detail))?;
            Ok(settings.photo_intake)
        })();
        match result {
            Ok(folders) => {
                self.folders = Some(folders);
                self.review = None;
                self.folder_error = None;
            }
            Err(error) => self.folder_error = Some(error),
        }
    }

    fn adjust_gap(&mut self, increase: bool) {
        let path = settings_path();
        let result = (|| {
            let mut settings =
                Settings::load(&path).map_err(|error| Message::from(error.notice()))?;
            let gap = &mut settings.photo_intake.rolling_gap_minutes;
            *gap = if increase {
                gap.saturating_add(5)
            } else {
                gap.saturating_sub(5)
            };
            settings
                .save(&path)
                .map_err(|detail| Message::new("intake-save-error").arg("detail", detail))?;
            Ok(settings.photo_intake)
        })();
        match result {
            Ok(folders) => {
                self.folders = Some(folders);
                self.review = None;
                self.folder_error = None;
            }
            Err(error) => self.folder_error = Some(error),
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
                view.error = None;
                view.save_draft();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn held_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy =
            self.busy || self.scanning || self.picking || matches!(&self.review, Some(Ok(_)));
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

    fn review_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = match &self.review {
            Some(Ok(review)) => review.groups.iter().map(|group| group.photos.len()).sum(),
            _ => 0,
        };
        let folder_configured = self
            .folders
            .as_ref()
            .is_some_and(|folders| folders.intake_folder.is_some());
        let status = if self.scanning {
            Some(cx.t("intake-scanning"))
        } else {
            match &self.review {
                Some(Ok(_)) if count == 0 => Some(cx.t("intake-review-empty")),
                Some(Ok(_)) => {
                    Some(cx.message(&Message::new("intake-review-count").arg("count", count)))
                }
                Some(Err(error)) => Some(cx.message(error)),
                None if !folder_configured => Some(cx.t("intake-configure-folder-first")),
                None => Some(cx.t("intake-ready-to-scan")),
            }
        };
        v_flex()
            .gap_2()
            .child(Label::new(cx.t("intake-review-heading")))
            .child(
                Button::new("intake-scan")
                    .label(cx.t("intake-scan"))
                    .primary()
                    .loading(self.scanning)
                    .disabled(
                        self.scanning
                            || self.picking
                            || matches!(&self.review, Some(Ok(_)))
                            || !folder_configured,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.scan(cx))),
            )
            .children(status.map(Label::new))
            .when(count > 0, |list| {
                let Some(Ok(review)) = &self.review else {
                    return list;
                };
                let rows = review
                    .groups
                    .iter()
                    .map(|group| {
                        1 + group
                            .photos
                            .iter()
                            .map(|p| {
                                1 + usize::from(p.timestamp.is_some())
                                    + p.warnings.len()
                                    + usize::from(p.gps.is_some())
                            })
                            .sum::<usize>()
                    })
                    .sum::<usize>();
                list.child(
                    uniform_list(
                        "intake-photos",
                        rows,
                        cx.processor(|view, range: std::ops::Range<usize>, _, cx| {
                            let Some(Ok(review)) = &view.review else {
                                return Vec::new();
                            };
                            let mut items = Vec::new();
                            for (index, group) in review.groups.iter().enumerate() {
                                let date = group.date.map_or_else(
                                    || cx.t("intake-unknown-date").to_string(),
                                    |d| d.to_string(),
                                );
                                let heading = cx.message(
                                    &Message::new("intake-group-heading")
                                        .arg("number", index + 1)
                                        .arg("date", date),
                                );
                                items.push((heading.to_string(), None));
                                for photo in &group.photos {
                                    let path = photo.path.to_string_lossy().into_owned();
                                    items.push((path.clone(), Some(path)));
                                    if let Some(timestamp) = photo.timestamp {
                                        items.push((
                                            cx.message(
                                                &Message::new("intake-candidate-time")
                                                    .arg("time", timestamp.to_string()),
                                            )
                                            .to_string(),
                                            None,
                                        ));
                                    }
                                    for warning in &photo.warnings {
                                        let key = match warning {
                                            PhotoWarning::MissingDate => {
                                                "intake-warning-missing-date"
                                            }
                                            PhotoWarning::MissingTime => {
                                                "intake-warning-missing-time"
                                            }
                                            PhotoWarning::MetadataConflict => {
                                                "intake-warning-conflict"
                                            }
                                        };
                                        let text = if *warning == PhotoWarning::MetadataConflict {
                                            format!(
                                                "{}: {}",
                                                cx.t(key),
                                                photo
                                                    .exif_timestamp
                                                    .map(|t| t.to_string())
                                                    .unwrap_or_default()
                                            )
                                        } else {
                                            cx.t(key).to_string()
                                        };
                                        items.push((text, None));
                                    }
                                    if let Some(gps) = &photo.gps {
                                        items.push((
                                            format!("{}: {gps}", cx.t("intake-gps-evidence")),
                                            None,
                                        ));
                                    }
                                }
                            }
                            let copy = cx.t("intake-copy-path");
                            range
                                .map(|index| {
                                    let (text, path) = &items[index];
                                    h_flex()
                                        .id(index)
                                        .w_full()
                                        .h(px(PHOTO_ROW_HEIGHT))
                                        .px_2()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis_middle()
                                                .child(SharedString::from(text.clone())),
                                        )
                                        .children(path.as_ref().map(|path| {
                                            let path = path.clone();
                                            Button::new("intake-copy-path")
                                                .label(copy.clone())
                                                .ghost()
                                                .small()
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(path.clone()),
                                                    );
                                                })
                                        }))
                                })
                                .collect()
                        }),
                    )
                    .h(px(PHOTO_ROW_HEIGHT * rows.min(8) as f32))
                    .border_1()
                    .border_color(cx.theme().border),
                )
            })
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

    fn session_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut section = v_flex().gap_3();
        let Some(Ok(session)) = &self.review else {
            return section;
        };
        if self.busy {
            let status = if self.confirming {
                cx.t("intake-confirming")
            } else if self.final_reviewing {
                cx.t("intake-final-reviewing")
            } else {
                cx.t("intake-session-busy")
            };
            return section.child(Label::new(status));
        }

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

        if self.final_review {
            section = section
                .child(Label::new(cx.t("intake-final-summary-heading")))
                .child(Label::new(cx.t("intake-final-instruction")));
            match &self.final_summary {
                Some(Ok(lines)) => {
                    for (index, line) in lines.iter().take(session.groups.len()).enumerate() {
                        section = section.child(Label::new(format!(
                            "{}: {}",
                            cx.message(
                                &Message::new("intake-final-group").arg("number", index + 1),
                            ),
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
                            Label::new(
                                cx.message(
                                    &Message::new("intake-blockers-heading")
                                        .arg("count", blocker_count),
                                ),
                            )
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
                section = section.child(
                    Label::new(display_session_error(error, cx)).text_color(cx.theme().danger),
                );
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
                                                let mut ledger =
                                                    UploadLedger::open(&database_path())
                                                        .map_err(|e| e.to_string())?;
                                                let forum = organizer_forum(&settings)?;
                                                let result = session.confirm_with_forum(
                                                    &settings,
                                                    &mut ledger,
                                                    &forum,
                                                )?;
                                                let held = held_photos(&ledger)
                                                    .map_err(|e| e.to_string())?;
                                                Ok::<_, String>((result, held))
                                            })(
                                            );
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
                                                crate::shell::set_organizer_attention(
                                                    attention, cx,
                                                );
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
            return section;
        }

        let Some((customer, date, staff)) = self
            .customer_input
            .as_ref()
            .zip(self.date_input.as_ref())
            .zip(self.staff_input.as_ref())
            .map(|((customer, date), staff)| (customer, date, staff))
        else {
            return section;
        };
        section = section
            .child(Label::new(cx.t("intake-edit-heading")))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(Label::new(cx.t("intake-customer-input")))
                            .child(Input::new(customer).small()),
                    )
                    .child(
                        Button::new("intake-check-customer")
                            .label(cx.t("intake-check-customer"))
                            .on_click(cx.listener(|view, _, _, cx| {
                                let Some(Ok(session)) = view.review.take() else {
                                    return;
                                };
                                let checked = view
                                    .customer_input
                                    .as_ref()
                                    .map(|input| input.read(cx).value().to_string())
                                    .unwrap_or_default();
                                view.busy = true;
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    let (session, result) = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let mut session = session;
                                            let result = (|| {
                                                let settings = Settings::load(&settings_path())
                                                    .map_err(|e| e.to_string())?;
                                                let forum = organizer_forum(&settings)?;
                                                session.refresh_catalog(&settings, &forum)
                                            })(
                                            );
                                            (session, result)
                                        })
                                        .await;
                                    this.update(cx, |view, cx| {
                                        view.busy = false;
                                        match result {
                                            Ok(()) => {
                                                view.review = Some(Ok(session));
                                                view.checked_customer = checked;
                                                view.error = None;
                                            }
                                            Err(error) => {
                                                view.review = Some(Ok(session));
                                                view.error = Some(error);
                                                view.checked_customer.clear();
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
                        v_flex()
                            .gap_1()
                            .child(Label::new(cx.t("intake-date-input")))
                            .child(Input::new(date).small()),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child(Label::new(cx.t("intake-staff-input")))
                            .child(Input::new(staff).small()),
                    )
                    .child(
                        Button::new("intake-session-staff")
                            .label(cx.t("intake-session-staff"))
                            .on_click(cx.listener(|view, _, _, cx| {
                                let value = view
                                    .staff_input
                                    .as_ref()
                                    .unwrap()
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .to_owned();
                                if let Some(Ok(session)) = &mut view.review {
                                    session.set_session_staff((!value.is_empty()).then_some(value));
                                }
                                view.error = None;
                                view.save_draft();
                                cx.notify();
                            })),
                    ),
            )
            .child(self.session_blockers(session, cx));

        for (index, group) in session.groups.iter().enumerate() {
            let customer = group
                .customer
                .as_deref()
                .map_or_else(|| cx.t("intake-unassigned").to_string(), str::to_owned);
            let date = group.date.map_or_else(
                || cx.t("intake-unknown-date").to_string(),
                |date| date.to_string(),
            );
            let staff = group
                .staff_override
                .as_deref()
                .or(session.session_staff.as_deref())
                .map_or_else(|| cx.t("intake-unassigned").to_string(), str::to_owned);
            let heading = cx.message(
                &Message::new("intake-group-heading")
                    .arg("number", index + 1)
                    .arg("date", date.clone()),
            );
            let mut group_card = v_flex()
                .gap_2()
                .px_2()
                .border_1()
                .border_color(cx.theme().border)
                .child(Label::new(heading))
                .child(Label::new(
                    cx.message(
                        &Message::new("intake-group-summary")
                            .arg("customer", customer)
                            .arg("date", date.clone())
                            .arg("staff", staff.clone()),
                    ),
                ));
            let group_index = index;
            let mut customer_controls = h_flex().flex_wrap().gap_1();
            for candidate in &session.customers {
                let candidate = candidate.clone();
                let selected = group.customer.as_deref() == Some(candidate.as_str());
                customer_controls = customer_controls.child(
                    Button::new(SharedString::from(format!(
                        "intake-select-customer-{group_index}-{candidate}"
                    )))
                    .small()
                    .selected(selected)
                    .label(candidate.clone())
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(Ok(session)) = &mut view.review {
                            view.error = session.select_customer(group_index, &candidate).err();
                        }
                        view.save_draft();
                        view.final_review = false;
                        cx.notify();
                    })),
                );
            }
            let name = self.checked_customer.clone();
            customer_controls = customer_controls.child(
                Button::new(("intake-create-customer", index))
                    .small()
                    .label(cx.t("intake-create-customer"))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let current = view
                            .customer_input
                            .as_ref()
                            .map(|input| input.read(cx).value().to_string())
                            .unwrap_or_default();
                        if name.is_empty() || current != name {
                            view.error = Some(cx.t("intake-check-first").to_string());
                        } else if let Some(Ok(session)) = &mut view.review {
                            view.error = session.create_customer(group_index, &name).err();
                            view.save_draft();
                            view.final_review = false;
                        }
                        cx.notify();
                    })),
            );
            group_card = group_card
                .child(Label::new(cx.t("intake-group-customer")))
                .child(customer_controls)
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(Label::new(cx.message(
                            &Message::new("intake-group-date").arg("date", date.clone()),
                        )))
                        .child(
                            Button::new(("intake-set-date", index))
                                .small()
                                .label(cx.t("intake-set-date"))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    let value = view
                                        .date_input
                                        .as_ref()
                                        .unwrap()
                                        .read(cx)
                                        .value()
                                        .to_string();
                                    match value.parse() {
                                        Ok(date) => {
                                            if let Some(Ok(session)) = &mut view.review {
                                                view.error =
                                                    session.confirm_date(group_index, date).err();
                                            }
                                        }
                                        Err(_) => {
                                            view.error =
                                                Some(cx.t("intake-invalid-date").to_string())
                                        }
                                    }
                                    view.save_draft();
                                    view.final_review = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(Label::new(cx.message(
                            &Message::new("intake-group-staff").arg("staff", staff.clone()),
                        )))
                        .child(
                            Button::new(("intake-set-override", index))
                                .small()
                                .label(cx.t("intake-set-override"))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    let value = view
                                        .staff_input
                                        .as_ref()
                                        .unwrap()
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_owned();
                                    if let Some(Ok(session)) = &mut view.review {
                                        view.error = session
                                            .set_staff_override(
                                                group_index,
                                                (!value.is_empty()).then_some(value),
                                            )
                                            .err();
                                    }
                                    view.save_draft();
                                    view.final_review = false;
                                    cx.notify();
                                })),
                        ),
                );
            if !session.catalog_posts().is_empty() {
                group_card = group_card.child(Label::new(cx.t("intake-group-posts")));
                for candidate in session.catalog_posts() {
                    let id = candidate.id.clone();
                    let title = candidate.title.clone();
                    group_card = group_card.child(
                        Button::new(SharedString::from(format!(
                            "intake-link-post-{group_index}-{id}"
                        )))
                        .small()
                        .label(format!("{}: {} ({})", cx.t("intake-link-post"), title, id))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if let Some(Ok(session)) = &mut view.review {
                                view.error = session
                                    .link_post(group_index, &CustomerPostId(id.clone()))
                                    .err();
                            }
                            view.save_draft();
                            view.final_review = false;
                            cx.notify();
                        })),
                    );
                }
            }
            let similar = session.similar_customers(&self.checked_customer);
            if !similar.is_empty() {
                group_card = group_card.child(Label::new(format!(
                    "{}: {}",
                    cx.t("intake-similar"),
                    similar.join(", ")
                )));
            }
            group_card = group_card.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new(("intake-hold-group", index))
                            .small()
                            .label(cx.t("intake-hold-group"))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                if let Some(Ok(session)) = &mut view.review {
                                    view.error = session.hold_group(group_index).err();
                                }
                                view.save_draft();
                                view.final_review = false;
                                cx.notify();
                            })),
                    )
                    .when(index + 1 < session.groups.len(), |row| {
                        row.child(
                            Button::new(("intake-merge", index))
                                .small()
                                .label(cx.t("intake-merge"))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if let Some(Ok(session)) = &mut view.review {
                                        view.error = session.merge(group_index).err();
                                    }
                                    view.save_draft();
                                    view.final_review = false;
                                    cx.notify();
                                })),
                        )
                    }),
            );
            let mut photos = v_flex()
                .gap_1()
                .child(Label::new(cx.t("intake-group-photos")));
            for (photo_index, photo) in group.photos.iter().enumerate() {
                let mut photo_row = h_flex()
                    .flex_wrap()
                    .gap_1()
                    .child(Label::new(photo.path.to_string_lossy().into_owned()));
                photo_row = photo_row.child(
                    Button::new(("intake-hold-photo", index * 100000 + photo_index))
                        .small()
                        .label(cx.t("intake-hold-photo"))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if let Some(Ok(session)) = &mut view.review {
                                view.error = session.hold_photo(group_index, photo_index).err();
                            }
                            view.save_draft();
                            view.final_review = false;
                            cx.notify();
                        })),
                );
                if photo_index > 0 {
                    photo_row = photo_row.child(
                        Button::new(("intake-split", index * 100000 + photo_index))
                            .small()
                            .label(cx.t("intake-split"))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                if let Some(Ok(session)) = &mut view.review {
                                    view.error = session.split(group_index, photo_index).err();
                                }
                                view.save_draft();
                                view.final_review = false;
                                cx.notify();
                            })),
                    );
                }
                for target in 0..session.groups.len() {
                    if target == index {
                        continue;
                    }
                    let label =
                        cx.message(&Message::new("intake-move-to").arg("number", target + 1));
                    photo_row = photo_row.child(
                        Button::new(SharedString::from(format!(
                            "intake-move-{index}-{photo_index}-{target}"
                        )))
                        .small()
                        .label(label)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if let Some(Ok(session)) = &mut view.review {
                                view.error =
                                    session.move_photo(group_index, photo_index, target).err();
                            }
                            view.save_draft();
                            view.final_review = false;
                            cx.notify();
                        })),
                    );
                }
                for warning in &photo.warnings {
                    let key = match warning {
                        PhotoWarning::MissingDate => "intake-warning-missing-date",
                        PhotoWarning::MissingTime => "intake-warning-missing-time",
                        PhotoWarning::MetadataConflict => "intake-warning-conflict",
                    };
                    photo_row =
                        photo_row.child(Label::new(cx.t(key)).text_color(cx.theme().warning));
                }
                photos = photos.child(photo_row);
            }
            group_card = group_card.child(photos);
            section = section.child(group_card);
        }

        if let Some(error) = &self.error {
            section = section
                .child(Label::new(display_session_error(error, cx)).text_color(cx.theme().danger));
        }
        section = section.child(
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
                ),
        );
        section
    }
}

impl Render for PhotoOrganizerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.customer_input.is_none() {
            if self.window.is_none() {
                self.window = Some(window.window_handle());
            }
            self.customer_input = Some(cx.new(|cx| InputState::new(window, cx)));
            self.date_input = Some(cx.new(|cx| InputState::new(window, cx)));
            self.staff_input = Some(cx.new(|cx| InputState::new(window, cx)));
        }
        let busy =
            self.busy || self.scanning || self.picking || matches!(&self.review, Some(Ok(_)));
        let mut folders = v_flex()
            .gap_2()
            .child(Label::new(cx.t("intake-settings-heading")));
        if let Some(config) = &mut self.folders {
            for folder in Folder::ALL {
                let path = (folder.field)(config).as_deref();
                let key = folder.label;
                folders = folders.child(
                    v_flex()
                        .gap_1()
                        .child(Label::new(cx.t(key)))
                        .child(Label::new(path.map_or_else(
                            || cx.t("intake-folder-unset"),
                            |path| path.to_string_lossy().into_owned().into(),
                        )))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new(SharedString::from(format!("{key}-choose")))
                                        .label(cx.t("intake-folder-choose"))
                                        .disabled(busy)
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.pick_folder(folder, cx);
                                        })),
                                )
                                .when(path.is_some(), |row| {
                                    row.child(
                                        Button::new(SharedString::from(format!("{key}-clear")))
                                            .label(cx.t("intake-folder-clear"))
                                            .disabled(busy)
                                            .on_click(cx.listener(move |view, _, _, cx| {
                                                view.save_folder(folder, None);
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                );
            }
            folders = folders.child(
                h_flex()
                    .gap_2()
                    .child(Label::new(cx.message(
                        &Message::new("intake-gap").arg("minutes", config.rolling_gap_minutes),
                    )))
                    .child(
                        Button::new("intake-gap-decrease")
                            .label(cx.t("intake-gap-decrease"))
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_gap(false);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("intake-gap-increase")
                            .label(cx.t("intake-gap-increase"))
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.adjust_gap(true);
                                cx.notify();
                            })),
                    ),
            );
        }
        GroupBox::new()
            .title(Label::new(cx.t("intake-heading")))
            .child(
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
                    ),
            )
            .when(!self.held_menu, |group| group.child(folders))
            .when(self.held_menu, |group| {
                group
                    .child(self.held_section(cx))
                    .children(self.error.as_ref().map(|error| {
                        Label::new(display_session_error(error, cx)).text_color(cx.theme().danger)
                    }))
            })
            .children(self.duplicate_results.iter().map(|(duplicate, retained)| {
                Label::new(
                    cx.message(
                        &Message::new("intake-duplicate-result")
                            .arg("duplicate", duplicate.display().to_string())
                            .arg("retained", retained.display().to_string()),
                    ),
                )
            }))
            .children(
                self.folder_error
                    .as_ref()
                    .map(|error| Label::new(cx.message(error)).text_color(cx.theme().danger)),
            )
            .when(!self.held_menu, |group| {
                group
                    .child(self.session_steps(cx))
                    .child(self.review_section(cx))
                    .child(self.session_controls(cx))
            })
    }
}
