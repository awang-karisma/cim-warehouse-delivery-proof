//! The Perlu Perhatian page: every Attention Item of both archives and Photo
//! Intake, grouped by kind, one card each. A card names its folder and
//! archive and offers its choices as one `Select` and one confirm button.
//! What the items are and what each choice does is in
//! [`crate::attention_items`]; this file only renders them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::label::Label;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Disableable, IndexPath, Sizable, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Window, div, px,
};
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::{
    EngineError, IdentityProblem, UnplacedReason, UploadEngine,
};

use crate::attention_items::{Group, Item, Resolution};
use crate::i18n::{Language, Message};
use crate::photo_organizer_view::hold_reason_key;
use crate::shell::{Translate, UploadKind};

/// What the page asks the window to do.
pub enum AttentionEvent {
    /// A choice was carried out in this archive: rescan it, so its table and
    /// the page show the result.
    Resolved(UploadKind),
    /// Open Foto Masuk's Held Photos review, with this photo selected.
    OpenHeldReview(Option<PathBuf>),
}

impl EventEmitter<AttentionEvent> for AttentionView {}

/// One entry of a card's `Select`: a choice, by its index in
/// [`Item::choices`].
#[derive(Clone)]
struct ChoiceItem {
    title: SharedString,
    index: usize,
}

impl SelectItem for ChoiceItem {
    type Value = usize;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &usize {
        &self.index
    }
}

type ChoiceSelect = Entity<SelectState<Vec<ChoiceItem>>>;

/// A card's `Select` and the choices it was built from.
struct CardChoice {
    choices: Vec<Resolution>,
    select: ChoiceSelect,
    _subscription: Subscription,
}

pub struct AttentionView {
    /// Per item key.
    selects: HashMap<String, CardChoice>,
    /// Items whose choice is being carried out.
    busy: HashSet<String>,
    /// Why an item's choice failed.
    errors: HashMap<String, Notice>,
    /// The language the choices were last labelled in.
    language: Option<Language>,
}

impl AttentionView {
    pub fn new() -> Self {
        Self {
            selects: HashMap::new(),
            busy: HashSet::new(),
            errors: HashMap::new(),
            language: None,
        }
    }

    /// Keeps one `Select` per item with choices, rebuilt when its choices or
    /// the language change; drops those of resolved items.
    fn sync_selects(&mut self, groups: &[Group], window: &mut Window, cx: &mut Context<Self>) {
        let language = crate::shell::language(cx);
        if self.language != Some(language) {
            self.selects.clear();
            self.language = Some(language);
        }
        let mut keys = HashSet::new();
        for item in groups.iter().flat_map(|group| &group.items) {
            let key = item.key();
            keys.insert(key.clone());
            let choices = item.choices();
            if choices.is_empty()
                || self
                    .selects
                    .get(&key)
                    .is_some_and(|card| card.choices == choices)
            {
                continue;
            }
            let archive = item.archive().unwrap_or(UploadKind::Customer);
            let entries: Vec<ChoiceItem> = choices
                .iter()
                .enumerate()
                .map(|(index, choice)| ChoiceItem {
                    title: cx.message(&choice_label(choice, archive)),
                    index,
                })
                .collect();
            let searchable = entries.len() > 8;
            // A single choice is preselected; several wait for staff to pick.
            let selected = (entries.len() == 1).then(|| IndexPath::new(0));
            let select =
                cx.new(|cx| SelectState::new(entries, selected, window, cx).searchable(searchable));
            let error_key = key.clone();
            let subscription = cx.subscribe(
                &select,
                move |view, _, _: &SelectEvent<Vec<ChoiceItem>>, cx| {
                    view.errors.remove(&error_key);
                    cx.notify();
                },
            );
            self.selects.insert(
                key,
                CardChoice {
                    choices: choices.to_vec(),
                    select,
                    _subscription: subscription,
                },
            );
        }
        self.selects.retain(|key, _| keys.contains(key));
        self.busy.retain(|key| keys.contains(key));
        self.errors.retain(|key, _| keys.contains(key));
    }

    /// Carries out the chosen resolution off the UI thread with the
    /// archive's engine, then asks for a rescan.
    fn confirm(&mut self, key: String, archive: UploadKind, cx: &mut Context<Self>) {
        let Some(card) = self.selects.get(&key) else {
            return;
        };
        let Some(choice) = card
            .select
            .read(cx)
            .selected_value()
            .and_then(|index| card.choices.get(*index))
            .cloned()
        else {
            return;
        };
        self.busy.insert(key.clone());
        self.errors.remove(&key);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { engine(archive).and_then(|engine| choice.apply(&engine)) })
                .await;
            this.update(cx, |view, cx| {
                view.busy.remove(&key);
                match result {
                    Ok(()) => cx.emit(AttentionEvent::Resolved(archive)),
                    Err(error) => {
                        view.errors.insert(key, error.notice().clone());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn group(&self, group: &Group, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(
                Label::new(cx.t(group.kind.heading_key()))
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(group.items.iter().map(|item| self.card(item, cx)))
    }

    fn card(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let key = item.key();
        let place = h_flex()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(Tag::secondary().small().child(match item.archive() {
                Some(archive) => cx.t(archive_key(archive)),
                None => cx.t("page-photo-intake"),
            }))
            .child(
                Label::new(
                    cx.message(&Message::new("attention-card-folder").arg("folder", item.folder())),
                )
                .text_sm()
                .text_color(cx.theme().muted_foreground),
            );
        let (title, detail, control) = match item {
            Item::Identity {
                archive, warning, ..
            } => {
                let old = match &warning.problem {
                    IdentityProblem::Renamed { old_name, .. } => old_name.as_str(),
                    _ => "",
                };
                let title = cx.message(
                    &Message::new(identity_key(&warning.problem, *archive))
                        .arg("customer", warning.customer.as_str())
                        .arg("old", old),
                );
                let detail = match &warning.problem {
                    IdentityProblem::Renamed { kept: true, .. } => {
                        Some(cx.t("attention-rename-kept"))
                    }
                    IdentityProblem::DuplicatePost => Some(cx.t(match archive {
                        UploadKind::Customer => "attention-duplicate-hint",
                        UploadKind::Supplier => "attention-supplier-duplicate-hint",
                    })),
                    _ => None,
                };
                (title, detail, self.choice_control(&key, *archive, cx))
            }
            Item::Similar {
                archive, warning, ..
            } => (
                cx.message(
                    &Message::new("customer-name-warning")
                        .arg("customer", warning.customer.as_str())
                        .arg("existing", warning.existing_title.as_str()),
                ),
                None,
                self.choice_control(&key, *archive, cx),
            ),
            Item::Held(held) => {
                let photo = held.moved.then(|| held.path.clone());
                let button = Button::new(SharedString::from(format!("open-held/{key}")))
                    .small()
                    .outline()
                    .label(cx.t(if held.draft {
                        "attention-open-session"
                    } else {
                        "attention-open-held-review"
                    }))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(AttentionEvent::OpenHeldReview(photo.clone()))
                    }));
                (
                    file_name(&held.path),
                    Some(cx.t(hold_reason_key(&held.reason))),
                    Some(h_flex().child(button).into_any_element()),
                )
            }
            Item::Unplaced { archive, photo } => {
                let path = photo.path.clone();
                let button = Button::new(SharedString::from(format!("reveal/{key}")))
                    .small()
                    .outline()
                    .label(cx.t("attention-reveal"))
                    .on_click(move |_, _, cx| cx.reveal_path(&path));
                (
                    file_name(&photo.path),
                    Some(cx.message(&unplaced_reason(&photo.reason, *archive))),
                    Some(h_flex().child(button).into_any_element()),
                )
            }
        };
        v_flex()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .child(Label::new(title).font_weight(FontWeight::MEDIUM))
            .child(place)
            .children(detail.map(|text| Label::new(text).text_color(cx.theme().muted_foreground)))
            .children(control)
            .children(self.errors.get(&key).map(|error| {
                Label::new(cx.message(&Message::from(error))).text_color(cx.theme().danger)
            }))
            .into_any_element()
    }

    /// The card's one `Select` of choices and its confirm button.
    fn choice_control(
        &self,
        key: &str,
        archive: UploadKind,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let card = self.selects.get(key)?;
        let busy = self.busy.contains(key);
        let chosen = card.select.read(cx).selected_value().is_some();
        let confirm_key = key.to_owned();
        Some(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    div().w(px(420.)).max_w_full().child(
                        Select::new(&card.select)
                            .small()
                            .menu_width(px(640.))
                            .placeholder(cx.t("attention-choose"))
                            .search_placeholder(cx.t("attention-search"))
                            .disabled(busy),
                    ),
                )
                .child(
                    Button::new(SharedString::from(format!("confirm/{key}")))
                        .small()
                        .primary()
                        .label(cx.t("attention-confirm"))
                        .loading(busy)
                        .disabled(busy || !chosen)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.confirm(confirm_key.clone(), archive, cx)
                        })),
                )
                .into_any_element(),
        )
    }
}

impl Render for AttentionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collected = crate::shell::attention_items(cx);
        self.sync_selects(&collected.groups, window, cx);
        if collected.is_empty() {
            return v_flex()
                .child(
                    Empty::new().header(
                        EmptyHeader::new()
                            .title(EmptyTitle::new().child(cx.t("attention-none-title")))
                            .description(EmptyDescription::new().child(cx.t("attention-none"))),
                    ),
                )
                .into_any_element();
        }
        let failed = UploadKind::ALL
            .into_iter()
            .filter(|kind| collected.check_failed[kind.index()])
            .map(|kind| {
                Alert::warning(
                    SharedString::from(format!("check-failed/{}", kind.index())),
                    cx.message(
                        &Message::new("attention-check-failed")
                            .arg("archive", cx.t(archive_key(kind)).as_ref()),
                    ),
                )
                .into_any_element()
            })
            .collect::<Vec<_>>();
        v_flex()
            .gap_6()
            .child(Label::new(cx.t("attention-intro")))
            .children(failed)
            .children(
                collected
                    .groups
                    .iter()
                    .map(|group| self.group(group, cx).into_any_element())
                    .collect::<Vec<_>>(),
            )
            .into_any_element()
    }
}

/// The engine of one archive.
fn engine(archive: UploadKind) -> Result<UploadEngine, EngineError> {
    use warehouse_delivery_proof::settings;
    match archive {
        UploadKind::Customer => settings::upload_engine(),
        UploadKind::Supplier => settings::supplier_upload_engine()?
            .ok_or_else(|| Notice::new("supplier-not-configured").into()),
    }
}

fn archive_key(archive: UploadKind) -> &'static str {
    match archive {
        UploadKind::Customer => "page-deliveries",
        UploadKind::Supplier => "page-supplier-receipts",
    }
}

fn file_name(path: &Path) -> SharedString {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
        .into()
}

/// How a choice reads in its `Select`.
fn choice_label(choice: &Resolution, archive: UploadKind) -> Message {
    match choice {
        Resolution::UpdateDiscord { .. } => Message::new(match archive {
            UploadKind::Customer => "identity-update-discord",
            UploadKind::Supplier => "supplier-identity-update-discord",
        }),
        Resolution::KeepDiscordName { .. } => Message::new("identity-keep-discord"),
        Resolution::RestoreMarker { .. } => Message::new("identity-restore"),
        Resolution::LinkPost { post, .. } | Resolution::LinkSimilar { post, .. } => {
            Message::new("identity-link-post")
                .arg("title", post.title.as_str())
                .arg("id", post.id.0.as_str())
        }
        Resolution::KeepHistory { .. } => Message::new("identity-acknowledge-missing"),
        Resolution::LinkHistory { folder, post, .. } => Message::new("identity-link-history")
            .arg("folder", folder.as_str())
            .arg("title", post.title.as_str())
            .arg("id", post.id.0.as_str()),
        Resolution::CreateNew { .. } => Message::new("intake-create-customer"),
    }
}

/// The notice text of an identity problem, with Customer or Supplier wording.
fn identity_key(problem: &IdentityProblem, archive: UploadKind) -> &'static str {
    let supplier = archive == UploadKind::Supplier;
    match (problem, supplier) {
        (IdentityProblem::MissingMarker, false) => "identity-missing-marker",
        (IdentityProblem::MissingMarker, true) => "supplier-identity-missing-marker",
        (IdentityProblem::AlteredMarker, false) => "identity-altered-marker",
        (IdentityProblem::AlteredMarker, true) => "supplier-identity-altered-marker",
        (IdentityProblem::DuplicatePost, false) => "identity-duplicate-post",
        (IdentityProblem::DuplicatePost, true) => "supplier-identity-duplicate-post",
        (IdentityProblem::UnknownPost, false) => "identity-unknown-post",
        (IdentityProblem::UnknownPost, true) => "supplier-identity-unknown-post",
        (IdentityProblem::AmbiguousHistory, false) => "identity-ambiguous-history",
        (IdentityProblem::AmbiguousHistory, true) => "supplier-identity-ambiguous-history",
        (IdentityProblem::UnresolvedCustomer, false) => "identity-unresolved-customer",
        (IdentityProblem::UnresolvedCustomer, true) => "supplier-identity-unresolved",
        (IdentityProblem::MissingFolder, false) => "identity-missing-folder",
        (IdentityProblem::MissingFolder, true) => "supplier-identity-missing-folder",
        (IdentityProblem::Renamed { .. }, false) => "identity-renamed",
        (IdentityProblem::Renamed { .. }, true) => "supplier-identity-renamed",
    }
}

/// Why a photo is unplaced, with Customer or Supplier wording.
fn unplaced_reason(reason: &UnplacedReason, archive: UploadKind) -> Message {
    let supplier = archive == UploadKind::Supplier;
    Message::new(match (reason, supplier) {
        (UnplacedReason::Root, false) => "unplaced-reason-root",
        (UnplacedReason::CustomerFolder, false) => "unplaced-reason-customer-folder",
        (UnplacedReason::InvalidDateFormat, false) => "unplaced-reason-invalid-date-format",
        (UnplacedReason::ImpossibleDate, false) => "unplaced-reason-impossible-date",
        (UnplacedReason::FutureDate, false) => "unplaced-reason-future-date",
        (UnplacedReason::TooDeep, false) => "unplaced-reason-too-deep",
        (UnplacedReason::CustomerNameTooLong, false) => "unplaced-reason-customer-name-too-long",
        (UnplacedReason::Root, true) => "supplier-unplaced-reason-root",
        (UnplacedReason::CustomerFolder, true) => "supplier-unplaced-reason-supplier-folder",
        (UnplacedReason::InvalidDateFormat, true) => "supplier-unplaced-reason-invalid-date-format",
        (UnplacedReason::ImpossibleDate, true) => "supplier-unplaced-reason-impossible-date",
        (UnplacedReason::FutureDate, true) => "supplier-unplaced-reason-future-date",
        (UnplacedReason::TooDeep, true) => "supplier-unplaced-reason-too-deep",
        (UnplacedReason::CustomerNameTooLong, true) => "supplier-unplaced-reason-name-too-long",
    })
}
