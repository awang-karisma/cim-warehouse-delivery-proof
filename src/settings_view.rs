//! Pengaturan: the settings page, built from GPUI Kit's `Settings`. Its
//! sections are the Discord connection, the folders, Photo Intake, language
//! and startup, and about. Each section has its own Simpan, and leaving a
//! section with unsaved changes asks first (Simpan, Buang, Batal).
//!
//! The rules (what counts as unsaved, where the page goes after an answer)
//! are in [`rules`]; the checks before saving are in
//! `warehouse_delivery_proof::setup_checks`, shared with first setup.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::PathPromptOptions;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::setting::{
    NumberFieldOptions, SelectIndex, SettingField, SettingGroup, SettingItem, SettingPage,
    Settings as SettingsPanel, SettingsState,
};
use gpui_kit::component::{Disableable, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use warehouse_delivery_proof::credentials::{CredentialStore, KeyringCredentialStore};
use warehouse_delivery_proof::proof_forum::discord::DiscordProofForum;
use warehouse_delivery_proof::settings::{self, PhotoIntakeSettings, Settings};
use warehouse_delivery_proof::setup_checks::{self, DiscordChoices, DiscordConnection};

use crate::build_info::{BUILD_DATE, COMMIT, VERSION};
use crate::i18n::{Language, Message};
use crate::severity::Severity;
use crate::shell::Translate;

use rules::{Draft, Navigator, Section};

/// Bumped whenever Pengaturan saves, so views that keep a copy of the
/// settings (Foto Masuk's folders) read them again.
#[derive(Default)]
pub(crate) struct SettingsRevision(pub u64);

impl Global for SettingsRevision {}

/// The revision views compare against to notice a save.
pub(crate) fn revision(cx: &App) -> u64 {
    cx.try_global::<SettingsRevision>().map_or(0, |r| r.0)
}

/// Tells every view that keeps a copy of the settings, and the uploaders,
/// that the settings changed on disk.
pub(crate) fn bump_revision(cx: &mut App) {
    cx.update_default_global::<SettingsRevision, _>(|revision, _| revision.0 += 1);
}

/// The unsaved-changes rule, free of the window so it can be tested.
pub(crate) mod rules {
    /// The sections of Pengaturan, in the order of its sidebar.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Section {
        Discord,
        Folders,
        PhotoIntake,
        LanguageStartup,
        About,
    }

    impl Section {
        pub const ALL: [Self; 5] = [
            Self::Discord,
            Self::Folders,
            Self::PhotoIntake,
            Self::LanguageStartup,
            Self::About,
        ];

        pub fn index(self) -> usize {
            Self::ALL
                .iter()
                .position(|section| *section == self)
                .expect("every section is in ALL")
        }

        pub fn from_index(index: usize) -> Option<Self> {
            Self::ALL.get(index).copied()
        }

        pub fn title_key(self) -> &'static str {
            match self {
                Self::Discord => "settings-section-discord",
                Self::Folders => "settings-section-folders",
                Self::PhotoIntake => "settings-section-photo-intake",
                Self::LanguageStartup => "settings-section-language-startup",
                Self::About => "about-heading",
            }
        }
    }

    /// A section's values as saved and as edited. It has unsaved changes
    /// while the two differ.
    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct Draft<T> {
        saved: T,
        edited: T,
    }

    impl<T: Clone + PartialEq> Draft<T> {
        pub fn new(saved: T) -> Self {
            Self {
                edited: saved.clone(),
                saved,
            }
        }

        pub fn saved(&self) -> &T {
            &self.saved
        }

        pub fn edited(&self) -> &T {
            &self.edited
        }

        pub fn edit(&mut self) -> &mut T {
            &mut self.edited
        }

        pub fn is_dirty(&self) -> bool {
            self.saved != self.edited
        }

        /// Buang: back to the saved values.
        pub fn discard(&mut self) {
            self.edited = self.saved.clone();
        }

        /// After Simpan: `value` is what was saved.
        pub fn mark_saved(&mut self, value: T) {
            self.saved = value.clone();
            self.edited = value;
        }
    }

    /// Which section is on display, and where staff asked to go while it had
    /// unsaved changes.
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) struct Navigator {
        shown: Section,
        asking: Option<Section>,
    }

    impl Default for Navigator {
        fn default() -> Self {
            Self {
                shown: Section::Discord,
                asking: None,
            }
        }
    }

    impl Navigator {
        pub fn shown(&self) -> Section {
            self.shown
        }

        /// The section staff asked to go to, while the question is open.
        #[cfg(test)]
        pub fn asking(&self) -> Option<Section> {
            self.asking
        }

        /// Staff asked to go to `to`. Goes there unless the shown section has
        /// unsaved changes; then returns `true`: ask "Simpan perubahan?" and
        /// stay until it is answered. Requests while asking are ignored.
        pub fn request(&mut self, to: Section, shown_dirty: bool) -> bool {
            if to == self.shown || self.asking.is_some() {
                return false;
            }
            if shown_dirty {
                self.asking = Some(to);
                true
            } else {
                self.shown = to;
                false
            }
        }

        /// Buang (after discarding), or Simpan once the save succeeded: go
        /// where staff asked to.
        pub fn proceed(&mut self) {
            if let Some(to) = self.asking.take() {
                self.shown = to;
            }
        }

        /// Batal, or Simpan failed: stay, so the changes and the reason are
        /// in view.
        pub fn stay(&mut self) {
            self.asking = None;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_draft_is_dirty_until_saved_or_discarded() {
            let mut draft = Draft::new(30u64);
            assert!(!draft.is_dirty());
            *draft.edit() = 35;
            assert!(draft.is_dirty());
            draft.discard();
            assert_eq!(*draft.edited(), 30);
            assert!(!draft.is_dirty());
            *draft.edit() = 40;
            draft.mark_saved(40);
            assert!(!draft.is_dirty());
            assert_eq!(*draft.saved(), 40);
            // Editing back to the saved value is not a change.
            *draft.edit() = 45;
            *draft.edit() = 40;
            assert!(!draft.is_dirty());
        }

        #[test]
        fn leaving_a_clean_section_goes_straight_there() {
            let mut nav = Navigator::default();
            assert!(!nav.request(Section::Folders, false));
            assert_eq!(nav.shown(), Section::Folders);
            assert_eq!(nav.asking(), None);
        }

        #[test]
        fn leaving_a_section_with_changes_asks_and_stays_until_answered() {
            let mut nav = Navigator::default();
            assert!(nav.request(Section::PhotoIntake, true));
            assert_eq!(nav.shown(), Section::Discord);
            assert_eq!(nav.asking(), Some(Section::PhotoIntake));
            // A second click while the question is open changes nothing.
            assert!(!nav.request(Section::About, true));
            assert_eq!(nav.asking(), Some(Section::PhotoIntake));
        }

        #[test]
        fn buang_or_a_successful_simpan_goes_on() {
            let mut nav = Navigator::default();
            nav.request(Section::About, true);
            nav.proceed();
            assert_eq!(nav.shown(), Section::About);
            assert_eq!(nav.asking(), None);
        }

        #[test]
        fn batal_or_a_failed_simpan_stays() {
            let mut nav = Navigator::default();
            nav.request(Section::About, true);
            nav.stay();
            assert_eq!(nav.shown(), Section::Discord);
            assert_eq!(nav.asking(), None);
            // Proceeding without a question open stays too.
            nav.proceed();
            assert_eq!(nav.shown(), Section::Discord);
        }

        #[test]
        fn the_same_section_is_never_asked_about() {
            let mut nav = Navigator::default();
            assert!(!nav.request(Section::Discord, true));
            assert_eq!(nav.asking(), None);
        }
    }
}

/// The folders section as edited.
#[derive(Clone, Debug, Default, PartialEq)]
struct FolderDraft {
    proof_folder: Option<PathBuf>,
    supplier_folder: Option<PathBuf>,
}

/// The language and startup section as edited.
#[derive(Clone, Debug, PartialEq)]
struct GeneralDraft {
    language: Language,
    start_on_boot: bool,
}

/// The three Photo Intake folders, each with its picker prompt.
#[derive(Clone, Copy)]
enum IntakeFolder {
    Intake,
    Duplicates,
    Holding,
}

impl IntakeFolder {
    const ALL: [Self; 3] = [Self::Intake, Self::Duplicates, Self::Holding];

    fn key(self) -> &'static str {
        match self {
            Self::Intake => "intake-folder",
            Self::Duplicates => "intake-duplicates-folder",
            Self::Holding => "intake-holding-folder",
        }
    }

    fn field(self, settings: &mut PhotoIntakeSettings) -> &mut Option<PathBuf> {
        match self {
            Self::Intake => &mut settings.intake_folder,
            Self::Duplicates => &mut settings.duplicates_folder,
            Self::Holding => &mut settings.holding_folder,
        }
    }
}

/// A server or forum in a picker.
#[derive(Clone)]
struct Choice {
    id: String,
    title: SharedString,
}

impl SelectItem for Choice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &String {
        &self.id
    }
}

type Picker = Entity<SelectState<Vec<Choice>>>;

/// A section's last result, under its Simpan.
type Status = Option<(Message, Severity)>;

pub(crate) struct SettingsView {
    panel: Entity<SettingsState>,
    nav: Navigator,
    discord: Draft<DiscordConnection>,
    folders: Draft<FolderDraft>,
    intake: Draft<PhotoIntakeSettings>,
    general: Draft<GeneralDraft>,
    status: [Status; Section::ALL.len()],
    token: Entity<InputState>,
    server: Picker,
    forum: Picker,
    supplier_forum: Picker,
    choices: DiscordChoices,
    choices_requested: bool,
    loading_choices: bool,
    saving: bool,
    store: Arc<dyn CredentialStore>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store: Arc<dyn CredentialStore> = Arc::new(KeyringCredentialStore);
        let loaded = Settings::load(&settings::settings_path());
        let token = store.get().ok().flatten().unwrap_or_default();
        if !token.trim().is_empty() {
            warehouse_delivery_proof::activity_log::redact(&token);
        }
        let (discord, folders, intake, start_on_boot, load_error) = match &loaded {
            Ok(saved) => (
                DiscordConnection::saved(saved, &token),
                FolderDraft {
                    proof_folder: Some(saved.proof_folder.clone())
                        .filter(|folder| !folder.as_os_str().is_empty()),
                    supplier_folder: saved.supplier_folder().map(Path::to_path_buf),
                },
                saved.photo_intake.clone(),
                saved.start_on_boot,
                None,
            ),
            Err(error) => (
                DiscordConnection {
                    token: token.clone(),
                    ..Default::default()
                },
                FolderDraft::default(),
                PhotoIntakeSettings::default(),
                true,
                Some(Message::from(error.notice())),
            ),
        };
        let placeholder = cx.t("setup-token-placeholder");
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .masked(true)
                .default_value(token)
        });
        let picker = |window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx))
        };
        let server = picker(window, cx);
        let forum = picker(window, cx);
        let supplier_forum = picker(window, cx);
        let panel = cx.new(|cx| SettingsState::new(window, cx));
        let subscriptions = vec![
            cx.observe_in(&panel, window, |this, panel, window, cx| {
                let index = panel.read(cx).selected_index().page_ix;
                if let Some(to) = Section::from_index(index) {
                    this.request_section(to, window, cx);
                }
            }),
            cx.subscribe(&token_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.discord.edit().token = input.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &server,
                window,
                |this, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
                    let SelectEvent::Confirm(value) = event;
                    let value = value.clone().unwrap_or_default();
                    if this.discord.edited().server_id != value {
                        this.discord.edit().server_id = value;
                        this.load_choices(window, cx);
                    }
                    cx.notify();
                },
            ),
            cx.subscribe(&forum, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                let SelectEvent::Confirm(value) = event;
                this.discord.edit().proof_forum_id = value.clone().unwrap_or_default();
                cx.notify();
            }),
            cx.subscribe(
                &supplier_forum,
                |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.discord.edit().supplier_proof_forum_id = value.clone().unwrap_or_default();
                    cx.notify();
                },
            ),
        ];
        let mut status: [Status; Section::ALL.len()] = Default::default();
        if let Some(error) = load_error {
            for slot in &mut status[..Section::About.index()] {
                *slot = Some((error.clone(), Severity::Error));
            }
        }
        let mut view = Self {
            panel,
            nav: Navigator::default(),
            discord: Draft::new(discord),
            folders: Draft::new(folders),
            intake: Draft::new(intake),
            general: Draft::new(GeneralDraft {
                language: crate::shell::language(cx),
                start_on_boot,
            }),
            status,
            token: token_input,
            server,
            forum,
            supplier_forum,
            choices: DiscordChoices::default(),
            choices_requested: false,
            loading_choices: false,
            saving: false,
            store,
            _subscriptions: subscriptions,
        };
        view.refresh_pickers(window, cx);
        view
    }

    fn is_dirty(&self, section: Section) -> bool {
        match section {
            Section::Discord => self.discord.is_dirty(),
            Section::Folders => self.folders.is_dirty(),
            Section::PhotoIntake => self.intake.is_dirty(),
            Section::LanguageStartup => self.general.is_dirty(),
            Section::About => false,
        }
    }

    fn set_status(&mut self, section: Section, message: Message, severity: Severity) {
        self.status[section.index()] = Some((message, severity));
    }

    /// Staff clicked a section in the panel's sidebar. The panel has already
    /// moved, so it is put back until the question is answered.
    fn request_section(&mut self, to: Section, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.nav.shown();
        if to == shown {
            return;
        }
        let ask = self.nav.request(to, self.is_dirty(shown));
        self.show_panel_page(self.nav.shown(), cx);
        if ask {
            self.ask_to_save(window, cx);
        }
        cx.notify();
    }

    fn show_panel_page(&self, section: Section, cx: &mut Context<Self>) {
        let index = SelectIndex {
            page_ix: section.index(),
            group_ix: None,
        };
        self.panel.update(cx, |panel, cx| {
            if panel.selected_index().page_ix != index.page_ix {
                panel.set_selected_index(index, cx);
            }
        });
    }

    fn ask_to_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let title = cx.t("settings-unsaved-title");
        let description = cx.message(
            &Message::new("settings-unsaved-description")
                .arg("section", cx.t(self.nav.shown().title_key()).as_ref()),
        );
        let labels = [
            cx.t("settings-save"),
            cx.t("settings-discard"),
            cx.t("settings-cancel"),
        ];
        window.open_alert_dialog(cx, move |alert, _, _| {
            let [save, discard, cancel] = labels.clone();
            let answer = |id: &'static str, label: SharedString, answer: Answer| {
                let view = view.clone();
                Button::new(id).label(label).on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    view.update(cx, |view, cx| view.answer(answer, window, cx));
                })
            };
            alert
                .title(title.clone())
                .description(description.clone())
                .keyboard(false)
                .footer(
                    DialogFooter::new()
                        .justify_center()
                        .child(answer("settings-unsaved-cancel", cancel, Answer::Cancel).outline())
                        .child(
                            answer("settings-unsaved-discard", discard, Answer::Discard).outline(),
                        )
                        .child(answer("settings-unsaved-save", save, Answer::Save).primary()),
                )
        });
    }

    fn answer(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.nav.shown();
        match answer {
            Answer::Cancel => self.nav.stay(),
            Answer::Discard => {
                self.discard(shown, window, cx);
                self.nav.proceed();
            }
            // The save goes on, or stays, when it has finished.
            Answer::Save => self.save(shown, window, cx),
        }
        self.show_panel_page(self.nav.shown(), cx);
        cx.notify();
    }

    /// A save finished: go on to the section staff asked for, if they did.
    fn after_save(&mut self, saved: bool, cx: &mut Context<Self>) {
        if saved {
            self.nav.proceed();
            bump_revision(cx);
        } else {
            self.nav.stay();
        }
        self.show_panel_page(self.nav.shown(), cx);
        cx.notify();
    }

    fn discard(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.status[section.index()] = None;
        match section {
            Section::Discord => {
                self.discord.discard();
                let token = self.discord.saved().token.clone();
                self.token
                    .update(cx, |input, cx| input.set_value(token, window, cx));
                self.refresh_pickers(window, cx);
                self.load_choices(window, cx);
            }
            Section::Folders => self.folders.discard(),
            Section::PhotoIntake => self.intake.discard(),
            Section::LanguageStartup => self.general.discard(),
            Section::About => {}
        }
    }

    fn save(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        match section {
            Section::Discord => self.save_discord(window, cx),
            Section::Folders => self.save_folders(cx),
            Section::PhotoIntake => self.save_photo_intake(cx),
            Section::LanguageStartup => self.save_general(cx),
            Section::About => self.after_save(true, cx),
        }
    }

    // MARK: Discord

    /// Reads the servers and forums the edited token's bot can see.
    fn load_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.discord.edited().token.trim().to_owned();
        if token.is_empty() {
            return;
        }
        warehouse_delivery_proof::activity_log::redact(&token);
        let server_id = self.discord.edited().server_id.clone();
        self.loading_choices = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let forum = DiscordProofForum::new(&token, "", "");
                    setup_checks::discord_choices(&forum, &server_id)
                })
                .await;
            this.update_in(cx, |view, window, cx| {
                view.loading_choices = false;
                match result {
                    Ok(choices) => view.choices = choices,
                    Err(failure) => view.set_status(
                        Section::Discord,
                        Message::new(failure.key()),
                        Severity::Error,
                    ),
                }
                view.refresh_pickers(window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Fills the pickers from the loaded choices, keeping the edited values
    /// (a saved id Discord didn't list stays, shown by its id).
    fn refresh_pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let edited = self.discord.edited().clone();
        let with_current = |mut choices: Vec<Choice>, current: &str| {
            if !current.is_empty() && !choices.iter().any(|choice| choice.id == current) {
                choices.push(Choice {
                    id: current.to_owned(),
                    title: current.to_owned().into(),
                });
            }
            choices
        };
        let servers = self
            .choices
            .servers
            .iter()
            .map(|server| Choice {
                id: server.id.clone(),
                title: server.name.clone().into(),
            })
            .collect();
        // Forums are listed for the server they were read for.
        let forums: Vec<Choice> =
            if self.choices.server_id.as_deref() == Some(edited.server_id.as_str()) {
                self.choices
                    .forums
                    .iter()
                    .map(|forum| Choice {
                        id: forum.id.clone(),
                        title: forum.name.clone().into(),
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let mut supplier = vec![Choice {
            id: String::new(),
            title: cx.t("settings-supplier-forum-none"),
        }];
        supplier.extend(forums.clone());
        fill_picker(
            &self.server,
            with_current(servers, &edited.server_id),
            &edited.server_id,
            window,
            cx,
        );
        fill_picker(
            &self.forum,
            with_current(forums, &edited.proof_forum_id),
            &edited.proof_forum_id,
            window,
            cx,
        );
        fill_picker(
            &self.supplier_forum,
            with_current(supplier, &edited.supplier_proof_forum_id),
            &edited.supplier_proof_forum_id,
            window,
            cx,
        );
    }

    /// Simpan: run the setup checks against Discord with the edited token,
    /// and save only if all pass.
    fn save_discord(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let connection = self.discord.edited().clone();
        let token = connection.token.trim().to_owned();
        if !token.is_empty() {
            warehouse_delivery_proof::activity_log::redact(&token);
        }
        self.saving = true;
        self.set_status(
            Section::Discord,
            Message::new("settings-discord-checking"),
            Severity::Info,
        );
        cx.notify();
        let store = self.store.clone();
        cx.spawn_in(window, async move |this, cx| {
            let saved = connection.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let forum = DiscordProofForum::new(&token, "", "");
                    setup_checks::save_discord_connection(
                        &forum,
                        store.as_ref(),
                        &settings::settings_path(),
                        &connection,
                    )
                })
                .await;
            this.update_in(cx, |view, window, cx| {
                view.saving = false;
                match result {
                    Ok(_) => {
                        let mut saved = saved;
                        saved.token = saved.token.trim().to_owned();
                        view.discord.mark_saved(saved);
                        view.refresh_pickers(window, cx);
                        view.set_status(
                            Section::Discord,
                            Message::new("settings-saved"),
                            Severity::Success,
                        );
                        view.after_save(true, cx);
                    }
                    Err(failure) => {
                        view.set_status(
                            Section::Discord,
                            Message::from(&failure.notice()),
                            Severity::Error,
                        );
                        view.after_save(false, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    // MARK: Folders

    fn pick_folder(
        &mut self,
        prompt: &'static str,
        apply: fn(&mut Self, PathBuf),
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.t(prompt)),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(path) = paths.into_iter().next()
            {
                this.update(cx, |view, cx| {
                    apply(view, path);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn save_folders(&mut self, cx: &mut Context<Self>) {
        let edited = self.folders.edited().clone();
        let result = setup_checks::save_folders(
            &settings::settings_path(),
            edited.proof_folder.clone(),
            edited.supplier_folder.clone(),
        );
        let saved = self.finish(Section::Folders, result.map(|_| ()));
        if saved {
            self.folders.mark_saved(edited);
        }
        self.after_save(saved, cx);
    }

    fn save_photo_intake(&mut self, cx: &mut Context<Self>) {
        let edited = self.intake.edited().clone();
        let result = if photo_intake_session_open() {
            Err(warehouse_delivery_proof::notice::Notice::new(
                "settings-intake-session-open",
            ))
        } else {
            setup_checks::save_photo_intake(&settings::settings_path(), edited.clone()).map(|_| ())
        };
        let saved = self.finish(Section::PhotoIntake, result);
        if saved {
            self.intake.mark_saved(edited);
        }
        self.after_save(saved, cx);
    }

    fn save_general(&mut self, cx: &mut Context<Self>) {
        let edited = self.general.edited().clone();
        let result = if edited.start_on_boot == self.general.saved().start_on_boot {
            Ok(())
        } else {
            save_start_on_boot(edited.start_on_boot)
        };
        let saved = self.finish(Section::LanguageStartup, result);
        if saved {
            crate::shell::set_language(edited.language, cx);
            self.general.mark_saved(edited);
        }
        self.after_save(saved, cx);
    }

    /// Shows a save's result under the section's Simpan; whether it saved.
    fn finish(
        &mut self,
        section: Section,
        result: Result<(), warehouse_delivery_proof::notice::Notice>,
    ) -> bool {
        match result {
            Ok(()) => {
                self.set_status(section, Message::new("settings-saved"), Severity::Success);
                true
            }
            Err(notice) => {
                self.set_status(section, Message::from(&notice), Severity::Error);
                false
            }
        }
    }

    // MARK: Pages

    fn discord_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let token = self.token.clone();
        let server = self.server.clone();
        let forum = self.forum.clone();
        let supplier_forum = self.supplier_forum.clone();
        let view = cx.entity();
        let loading = self.loading_choices;
        let reload_label = cx.t("settings-discord-reload");
        let loading_label = cx.t("settings-discord-loading");
        let none_label = cx.t("settings-discord-pick");
        let none_server = none_label.clone();
        let none_forum = none_label.clone();
        let busy = self.saving;
        SettingPage::new(cx.t(Section::Discord.title_key()))
            .resettable(false)
            .description(cx.t("settings-discord-description"))
            .group(
                SettingGroup::new()
                    .item(
                        SettingItem::new(
                            cx.t("settings-token"),
                            SettingField::render(move |_, _, _| {
                                Input::new(&token).mask_toggle().w(px(320.))
                            }),
                        )
                        .description(cx.t("setup-token-help")),
                    )
                    .item(SettingItem::new(
                        cx.t("setup-server-label"),
                        SettingField::render(move |_, _, _| {
                            Select::new(&server)
                                .placeholder(none_server.clone())
                                .w(px(320.))
                        }),
                    ))
                    .item(SettingItem::new(
                        cx.t("setup-forum-label"),
                        SettingField::render(move |_, _, _| {
                            Select::new(&forum)
                                .placeholder(none_forum.clone())
                                .w(px(320.))
                        }),
                    ))
                    .item(
                        SettingItem::new(
                            cx.t("settings-supplier-forum"),
                            SettingField::render(move |_, _, _| {
                                Select::new(&supplier_forum)
                                    .placeholder(none_label.clone())
                                    .w(px(320.))
                            }),
                        )
                        .description(cx.t("settings-supplier-forum-help")),
                    )
                    .item(SettingItem::render(move |_, _, _| {
                        let view = view.clone();
                        h_flex().gap_2().child(
                            Button::new("settings-discord-reload")
                                .label(if loading {
                                    loading_label.clone()
                                } else {
                                    reload_label.clone()
                                })
                                .loading(loading)
                                .disabled(loading || busy)
                                .outline()
                                .small()
                                .on_click(move |_, window, cx| {
                                    view.update(cx, |view, cx| view.load_choices(window, cx));
                                }),
                        )
                    })),
            )
            .group(self.save_group(Section::Discord, cx))
    }

    fn folders_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let edited = self.folders.edited();
        let proof = self.folder_item(
            "settings-folder-proof",
            None,
            edited.proof_folder.as_deref(),
            "setup-folder-picker",
            |view, path| view.folders.edit().proof_folder = Some(path),
            None,
            cx,
        );
        let supplier = self.folder_item(
            "settings-folder-supplier",
            Some("settings-folder-supplier-help"),
            edited.supplier_folder.as_deref(),
            "supplier-folder-picker",
            |view, path| view.folders.edit().supplier_folder = Some(path),
            Some(|view: &mut Self| view.folders.edit().supplier_folder = None),
            cx,
        );
        SettingPage::new(cx.t(Section::Folders.title_key()))
            .resettable(false)
            .description(cx.t("settings-folders-description"))
            .group(SettingGroup::new().item(proof).item(supplier))
            .group(self.save_group(Section::Folders, cx))
    }

    fn photo_intake_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let mut group = SettingGroup::new();
        for folder in IntakeFolder::ALL {
            let mut edited = self.intake.edited().clone();
            let path = folder.field(&mut edited).clone();
            let apply: fn(&mut Self, PathBuf) = match folder {
                IntakeFolder::Intake => |view, path| view.intake.edit().intake_folder = Some(path),
                IntakeFolder::Duplicates => {
                    |view, path| view.intake.edit().duplicates_folder = Some(path)
                }
                IntakeFolder::Holding => {
                    |view, path| view.intake.edit().holding_folder = Some(path)
                }
            };
            let clear: fn(&mut Self) = match folder {
                IntakeFolder::Intake => |view| view.intake.edit().intake_folder = None,
                IntakeFolder::Duplicates => |view| view.intake.edit().duplicates_folder = None,
                IntakeFolder::Holding => |view| view.intake.edit().holding_folder = None,
            };
            group = group.item(self.folder_item(
                folder.key(),
                None,
                path.as_deref(),
                folder.key(),
                apply,
                Some(clear),
                cx,
            ));
        }
        let view = cx.entity();
        let set_view = view.clone();
        group = group.item(
            SettingItem::new(
                cx.t("settings-intake-gap"),
                SettingField::number_input(
                    NumberFieldOptions {
                        min: 1.,
                        max: 24. * 60.,
                        step: 5.,
                    },
                    move |cx| view.read(cx).intake.edited().rolling_gap_minutes as f64,
                    move |value, cx| {
                        set_view.update(cx, |view, cx| {
                            view.intake.edit().rolling_gap_minutes = value.round().max(1.) as u64;
                            cx.notify();
                        })
                    },
                ),
            )
            .description(cx.t("settings-intake-gap-help")),
        );
        SettingPage::new(cx.t(Section::PhotoIntake.title_key()))
            .resettable(false)
            .description(cx.t("settings-intake-description"))
            .group(group)
            .group(self.save_group(Section::PhotoIntake, cx))
    }

    fn general_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let view = cx.entity();
        let language_view = view.clone();
        let set_language_view = view.clone();
        let boot_view = view.clone();
        let set_boot_view = view;
        let languages = Language::ALL
            .map(|language| (language.code().into(), cx.t(language.name_key())))
            .to_vec();
        SettingPage::new(cx.t(Section::LanguageStartup.title_key()))
            .resettable(false)
            .group(
                SettingGroup::new()
                    .item(SettingItem::new(
                        cx.t("language-heading"),
                        SettingField::dropdown(
                            languages,
                            move |cx| {
                                language_view
                                    .read(cx)
                                    .general
                                    .edited()
                                    .language
                                    .code()
                                    .into()
                            },
                            move |code, cx| {
                                set_language_view.update(cx, |view, cx| {
                                    if let Some(language) = Language::ALL
                                        .into_iter()
                                        .find(|l| l.code() == code.as_ref())
                                    {
                                        view.general.edit().language = language;
                                        cx.notify();
                                    }
                                })
                            },
                        ),
                    ))
                    .item(
                        SettingItem::new(
                            cx.t("setup-step-start"),
                            SettingField::switch(
                                move |cx| boot_view.read(cx).general.edited().start_on_boot,
                                move |enabled, cx| {
                                    set_boot_view.update(cx, |view, cx| {
                                        view.general.edit().start_on_boot = enabled;
                                        cx.notify();
                                    })
                                },
                            ),
                        )
                        .description(cx.t("setup-start-help")),
                    ),
            )
            .group(self.save_group(Section::LanguageStartup, cx))
    }

    fn about_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let build_date: SharedString = if BUILD_DATE.is_empty() {
            cx.t("about-build-date-unknown")
        } else {
            BUILD_DATE.into()
        };
        let labels = [
            cx.t("about-version"),
            cx.t("about-commit"),
            cx.t("about-build-date"),
        ];
        let tray = cx.t("settings-about-tray");
        SettingPage::new(cx.t(Section::About.title_key()))
            .resettable(false)
            .group(
                SettingGroup::new().item(SettingItem::render(move |_, _, _| {
                    let [version, commit, date] = labels.clone();
                    v_flex()
                        .gap_3()
                        .child(
                            DescriptionList::vertical()
                                .columns(1)
                                .bordered(false)
                                .item(version, VERSION, 1)
                                .item(commit, COMMIT, 1)
                                .item(date, build_date.clone(), 1),
                        )
                        .child(Label::new(tray.clone()).text_sm())
                })),
            )
    }

    /// A folder row: its path (or "Belum diatur"), "Pilih folder" and, for
    /// an optional folder, "Kosongkan".
    #[allow(clippy::too_many_arguments)]
    fn folder_item(
        &self,
        title: &'static str,
        description: Option<&'static str>,
        path: Option<&Path>,
        prompt: &'static str,
        apply: fn(&mut Self, PathBuf),
        clear: Option<fn(&mut Self)>,
        cx: &mut Context<Self>,
    ) -> SettingItem {
        let view = cx.entity();
        let shown: SharedString = path.map_or_else(
            || cx.t("intake-folder-unset"),
            |path| path.display().to_string().into(),
        );
        let has_path = path.is_some();
        let choose = cx.t("intake-folder-choose");
        let clear_label = cx.t("settings-folder-clear");
        let item = SettingItem::new(
            cx.t(title),
            SettingField::render(move |_, _, _| {
                let pick_view = view.clone();
                let clear_view = view.clone();
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .justify_end()
                    .child(Label::new(shown.clone()).text_sm())
                    .child(
                        Button::new(SharedString::from(format!("{title}-choose")))
                            .label(choose.clone())
                            .outline()
                            .small()
                            .on_click(move |_, _, cx| {
                                pick_view.update(cx, |view, cx| view.pick_folder(prompt, apply, cx))
                            }),
                    )
                    .when_some(clear.filter(|_| has_path), |row, clear| {
                        row.child(
                            Button::new(SharedString::from(format!("{title}-clear")))
                                .label(clear_label.clone())
                                .ghost()
                                .small()
                                .on_click(move |_, _, cx| {
                                    clear_view.update(cx, |view, cx| {
                                        clear(view);
                                        cx.notify();
                                    })
                                }),
                        )
                    })
            }),
        );
        match description {
            Some(key) => item.description(cx.t(key)),
            None => item,
        }
    }

    /// The section's Simpan, with the result of the last one above it.
    fn save_group(&self, section: Section, cx: &mut Context<Self>) -> SettingGroup {
        let view = cx.entity();
        let dirty = self.is_dirty(section);
        // "Saved" no longer holds once the section is edited again.
        let status = self.status[section.index()]
            .as_ref()
            .filter(|(_, severity)| !(dirty && *severity == Severity::Success))
            .map(|(message, severity)| (cx.message(message), *severity));
        let busy = self.saving && section == Section::Discord;
        let label = cx.t("settings-save");
        let unsaved = cx.t("settings-unsaved-hint");
        SettingGroup::new().item(SettingItem::render(move |_, _, _| {
            let view = view.clone();
            v_flex()
                .w_full()
                .gap_3()
                .when_some(status.clone(), |column, (text, severity)| {
                    let id = SharedString::from(format!("settings-status-{}", section.index()));
                    column.child(match severity {
                        Severity::Error => Alert::error(id, text),
                        Severity::Success => Alert::success(id, text),
                        Severity::Info => Alert::info(id, text),
                    })
                })
                .child(
                    h_flex()
                        .gap_3()
                        .justify_end()
                        .when(dirty, |row| {
                            row.child(Label::new(unsaved.clone()).text_sm())
                        })
                        .child(
                            Button::new(SharedString::from(format!(
                                "settings-save-{}",
                                section.index()
                            )))
                            .label(label.clone())
                            .primary()
                            .loading(busy)
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                view.update(cx, |view, cx| {
                                    view.save(section, window, cx);
                                    cx.notify();
                                })
                            }),
                        ),
                )
        }))
    }
}

fn fill_picker(
    picker: &Picker,
    items: Vec<Choice>,
    value: &str,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    picker.update(cx, |picker, cx| {
        picker.set_items(items, window, cx);
        picker.set_selected_value(&value.to_owned(), window, cx);
    });
}

/// How staff answered "Simpan perubahan?".
#[derive(Clone, Copy, Debug)]
enum Answer {
    Save,
    Discard,
    Cancel,
}

/// Whether Foto Masuk has an Organization Session in progress, whose folders
/// must not change under it.
fn photo_intake_session_open() -> bool {
    use warehouse_delivery_proof::photo_organizer::OrganizationSession;
    use warehouse_delivery_proof::upload_ledger::UploadLedger;
    let Ok(settings) = Settings::load(&settings::settings_path()) else {
        return false;
    };
    UploadLedger::open(&settings::database_path())
        .ok()
        .and_then(|ledger| OrganizationSession::load_draft(&settings, &ledger).ok())
        .flatten()
        .is_some()
}

fn save_start_on_boot(enabled: bool) -> Result<(), warehouse_delivery_proof::notice::Notice> {
    use warehouse_delivery_proof::notice::Notice;
    let path = settings::settings_path();
    let mut saved = Settings::load(&path).map_err(|error| error.notice().clone())?;
    crate::start_on_boot::system()
        .and_then(|boot| boot.set_enabled(enabled))
        .map_err(|detail| Notice::new("settings-start-error").arg("detail", detail))?;
    saved.start_on_boot = enabled;
    saved
        .save(&path)
        .map_err(|detail| Notice::new("settings-save-error").arg("detail", detail))
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.choices_requested {
            self.choices_requested = true;
            self.load_choices(window, cx);
        }
        let pages = [
            self.discord_page(cx),
            self.folders_page(cx),
            self.photo_intake_page(cx),
            self.general_page(cx),
            self.about_page(cx),
        ];
        div().size_full().child(
            SettingsPanel::new("settings")
                .state(&self.panel)
                .searchable(false)
                .sidebar_width(px(220.))
                .pages(pages),
        )
    }
}
