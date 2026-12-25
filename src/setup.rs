//! First-run setup and settings persistence.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::PathPromptOptions;
use gpui_kit::Task;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::collapsible::Collapsible;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::stepper::{Stepper, StepperItem};
use gpui_kit::component::{Disableable, Selectable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::credentials::{CredentialStore, KeyringCredentialStore};
use warehouse_delivery_proof::proof_forum::discord::DiscordProofForum;
use warehouse_delivery_proof::proof_forum::{SetupForum, bot_invite_url};

use crate::i18n::{Language, Message};
use crate::severity::Severity;
use crate::shell::Translate;
use warehouse_delivery_proof::settings::{self, Settings};
use warehouse_delivery_proof::setup_checks::{
    self, CheckFailure, DiscordChoices, DiscordConnection,
};

pub fn needs_setup() -> bool {
    let path = settings::settings_path();
    let Ok(existing) = Settings::load(&path) else {
        return true;
    };
    let store = KeyringCredentialStore;
    !settings::is_complete(&existing, &store)
}

pub struct SetupCompleted;

impl EventEmitter<SetupCompleted> for SetupView {}

pub struct AppRoot {
    setup: Option<Entity<SetupView>>,
    main: Option<Entity<crate::shell::main_window::MainWindow>>,
}

impl AppRoot {
    fn subscribe_setup(
        cx: &mut Context<Self>,
        setup: &Entity<SetupView>,
        window_handle: gpui::AnyWindowHandle,
    ) {
        cx.subscribe(setup, move |root, _, _: &SetupCompleted, cx| {
            // The uploaders found nothing to upload to at start-up; let
            // them try now rather than at the next rescan.
            crate::settings_view::bump_revision(cx);
            if let Ok(main) = cx.update_window(window_handle, |_, window, cx| {
                cx.new(|cx| crate::shell::main_window::MainWindow::new(window, cx))
            }) {
                root.setup = None;
                root.main = Some(main);
                cx.notify();
            }
        })
        .detach();
    }

    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        first_run: bool,
        window_handle: gpui::AnyWindowHandle,
    ) -> Self {
        if first_run {
            let setup = cx.new(|cx| SetupView::new(window, cx));
            Self::subscribe_setup(cx, &setup, window_handle);
            Self {
                setup: Some(setup),
                main: None,
            }
        } else {
            let main = cx.new(|cx| crate::shell::main_window::MainWindow::new(window, cx));
            Self {
                setup: None,
                main: Some(main),
            }
        }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(setup) = &self.setup {
            setup.clone().into_any_element()
        } else {
            self.main
                .as_ref()
                .expect("setup handoff must create the main window")
                .clone()
                .into_any_element()
        }
    }
}

/// The wizard's steps, in order. Each holds one task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Language,
    Folder,
    Token,
    Invite,
    Discord,
    Supplier,
    Start,
}

impl Step {
    const ALL: [Self; 7] = [
        Self::Language,
        Self::Folder,
        Self::Token,
        Self::Invite,
        Self::Discord,
        Self::Supplier,
        Self::Start,
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|step| *step == self)
            .expect("every step is in ALL")
    }

    fn next(self) -> Self {
        Self::ALL.get(self.index() + 1).copied().unwrap_or(self)
    }

    fn previous(self) -> Self {
        Self::ALL[self.index().saturating_sub(1)]
    }

    fn is_last(self) -> bool {
        self == Self::Start
    }

    /// The step's name in the stepper and its heading.
    fn title_key(self) -> &'static str {
        match self {
            Self::Language => "setup-step-language",
            Self::Folder => "setup-step-folder",
            Self::Token => "setup-step-token",
            Self::Invite => "setup-step-invite",
            Self::Discord => "setup-step-discord",
            Self::Supplier => "setup-step-supplier",
            Self::Start => "setup-step-start",
        }
    }
}

/// What the wizard knows so far: all that decides whether a step may advance.
#[derive(Clone, Debug, Default)]
struct Progress {
    proof_folder: bool,
    token_typed: bool,
    /// The typed token is the one Discord accepted.
    token_checked: bool,
    /// The bot is on at least one server.
    servers_found: bool,
    server_chosen: bool,
    forum_chosen: bool,
    /// The bot's permissions in the chosen forum were checked and suffice.
    forum_verified: bool,
    supplier_folder: bool,
    supplier_forum: bool,
}

/// What "Lanjut" does on a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Advance {
    Go,
    /// Check the typed token with Discord, then go on.
    CheckToken,
    /// Check the bot's permissions in the chosen forum, then go on.
    CheckForum,
    /// The last step: check everything and save.
    Save,
    /// Stay, and say why (a message key).
    Blocked(&'static str),
}

fn advance(step: Step, progress: &Progress) -> Advance {
    match step {
        Step::Language => Advance::Go,
        Step::Folder if progress.proof_folder => Advance::Go,
        Step::Folder => Advance::Blocked("setup-folder-required"),
        Step::Token if progress.token_checked => Advance::Go,
        Step::Token if progress.token_typed => Advance::CheckToken,
        Step::Token => Advance::Blocked("setup-token-required"),
        Step::Invite if progress.servers_found => Advance::Go,
        Step::Invite => Advance::Blocked("setup-invite-pending"),
        Step::Discord if !progress.server_chosen || !progress.forum_chosen => {
            Advance::Blocked("setup-fields-required")
        }
        Step::Discord if progress.forum_verified => Advance::Go,
        Step::Discord => Advance::CheckForum,
        // The Supplier archive is set as a whole or not at all.
        Step::Supplier if progress.supplier_folder == progress.supplier_forum => Advance::Go,
        Step::Supplier => Advance::Blocked("supplier-settings-required"),
        Step::Start => Advance::Save,
    }
}

/// A server or forum in a picker; an empty id is the "none" entry.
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

pub struct SetupView {
    step: Step,
    language: Language,
    proof_folder: Option<PathBuf>,
    supplier_folder: Option<PathBuf>,
    token: Entity<InputState>,
    server_input: Entity<InputState>,
    forum_input: Entity<InputState>,
    server_picker: Picker,
    forum_picker: Picker,
    supplier_picker: Picker,
    server_id: String,
    forum_id: String,
    supplier_forum_id: String,
    choices: DiscordChoices,
    /// The server and forum whose permissions were checked and suffice.
    forum_verified: Option<(String, String)>,
    permission_missing: bool,
    ids_open: bool,
    invite_url: Option<String>,
    invite_opened: bool,
    checked_token: Option<String>,
    poll: Option<Task<()>>,
    start_on_boot: bool,
    status: Option<Message>,
    status_severity: Severity,
    busy: bool,
    store: Arc<dyn CredentialStore>,
    setup: Option<Arc<dyn SetupForum>>,
    _subscriptions: Vec<Subscription>,
}

impl SetupView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let defaults = load_existing_settings();
        let saved_token = KeyringCredentialStore
            .get()
            .ok()
            .flatten()
            .unwrap_or_default();
        if !saved_token.trim().is_empty() {
            warehouse_delivery_proof::activity_log::redact(&saved_token);
        }
        let server_id = defaults
            .as_ref()
            .map(|s| s.server_id.clone())
            .unwrap_or_default();
        let forum_id = defaults
            .as_ref()
            .map(|s| s.proof_forum_id.clone())
            .unwrap_or_default();
        let supplier_forum_id = defaults
            .as_ref()
            .and_then(|s| s.supplier_proof_forum_id())
            .unwrap_or_default()
            .to_owned();
        let token_placeholder = cx.t("setup-token-placeholder");
        let token = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(token_placeholder)
                .masked(true)
                .default_value(saved_token)
        });
        let server_placeholder = cx.t("setup-server-id-placeholder");
        let server_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(server_placeholder)
                .default_value(server_id.clone())
        });
        let forum_placeholder = cx.t("setup-forum-id-placeholder");
        let forum_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(forum_placeholder)
                .default_value(forum_id.clone())
        });
        let picker = |window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx))
        };
        let server_picker = picker(window, cx);
        let forum_picker = picker(window, cx);
        let supplier_picker = picker(window, cx);
        let subscriptions = vec![
            cx.subscribe(&token, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&server_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().trim().to_owned();
                    if value != this.server_id {
                        this.server_id = value;
                        this.forum_verified = None;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe(&forum_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().trim().to_owned();
                    if value != this.forum_id {
                        this.forum_id = value;
                        this.forum_verified = None;
                        this.permission_missing = false;
                        cx.notify();
                    }
                }
            }),
            cx.subscribe_in(
                &server_picker,
                window,
                |this, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.pick_server(value.clone().unwrap_or_default(), window, cx);
                },
            ),
            cx.subscribe_in(
                &forum_picker,
                window,
                |this, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.pick_forum(value.clone().unwrap_or_default(), window, cx);
                },
            ),
            cx.subscribe(
                &supplier_picker,
                |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.supplier_forum_id = value.clone().unwrap_or_default();
                    cx.notify();
                },
            ),
        ];
        let mut view = Self {
            step: Step::Language,
            language: crate::i18n::system_language(),
            proof_folder: defaults
                .as_ref()
                .map(|s| s.proof_folder.clone())
                .filter(|folder| !folder.as_os_str().is_empty()),
            supplier_folder: defaults
                .as_ref()
                .and_then(|s| s.supplier_folder())
                .map(std::path::Path::to_path_buf),
            token,
            server_input,
            forum_input,
            server_picker,
            forum_picker,
            supplier_picker,
            server_id,
            forum_id,
            supplier_forum_id,
            choices: DiscordChoices::default(),
            forum_verified: None,
            permission_missing: false,
            ids_open: false,
            invite_url: None,
            invite_opened: false,
            checked_token: None,
            poll: None,
            start_on_boot: defaults
                .as_ref()
                .map(|settings| settings.start_on_boot)
                .unwrap_or(true),
            status: None,
            status_severity: Severity::Error,
            busy: false,
            store: Arc::new(KeyringCredentialStore),
            setup: None,
            _subscriptions: subscriptions,
        };
        view.refresh_pickers(window, cx);
        view
    }

    fn set_status(&mut self, key: &'static str) {
        self.status = Some(Message::new(key));
        self.status_severity = crate::severity::setup_status(key);
    }

    fn typed_token(&self, cx: &App) -> String {
        self.token.read(cx).value().trim().to_owned()
    }

    fn progress(&self, cx: &App) -> Progress {
        let token = self.typed_token(cx);
        Progress {
            proof_folder: self.proof_folder.is_some(),
            token_typed: !token.is_empty(),
            token_checked: self.checked_token.as_deref() == Some(token.as_str()),
            servers_found: !self.choices.servers.is_empty(),
            server_chosen: !self.server_id.is_empty(),
            forum_chosen: !self.forum_id.is_empty(),
            forum_verified: self.forum_verified.as_ref()
                == Some(&(self.server_id.clone(), self.forum_id.clone())),
            supplier_folder: self.supplier_folder.is_some(),
            supplier_forum: !self.supplier_forum_id.is_empty(),
        }
    }

    /// "Lanjut", or "Simpan dan mulai" on the last step.
    fn go_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match advance(self.step, &self.progress(cx)) {
            Advance::Go => {
                self.status = None;
                self.step = self.step.next();
            }
            Advance::CheckToken => self.check_token(window, cx),
            Advance::CheckForum => self.check_forum(true, window, cx),
            Advance::Save => self.save(cx),
            Advance::Blocked(key) => self.set_status(key),
        }
        cx.notify();
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.status = None;
        self.step = self.step.previous();
        cx.notify();
    }

    fn choose_folder(&mut self, supplier: bool, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.t(if supplier {
                "supplier-folder-picker"
            } else {
                "setup-folder-picker"
            })),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                this.update(cx, |view, cx| {
                    let folder = paths.into_iter().next();
                    if supplier {
                        view.supplier_folder = folder;
                    } else {
                        view.proof_folder = folder;
                    }
                    view.status = None;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn check_token(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.typed_token(cx);
        if token.is_empty() {
            self.set_status(CheckFailure::TokenRequired.key());
            cx.notify();
            return;
        }
        warehouse_delivery_proof::activity_log::redact(&token);
        let forum = Arc::new(DiscordProofForum::new(&token, "", ""));
        let for_check = forum.clone();
        self.setup = Some(forum);
        self.busy = true;
        self.set_status("setup-checking");
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let checked = token.clone();
            let result = cx
                .background_executor()
                .spawn(async move { setup_checks::check_token(for_check.as_ref(), &token) })
                .await;
            this.update_in(cx, |view, window, cx| {
                view.busy = false;
                match result {
                    Ok(identity) => {
                        view.invite_url = Some(bot_invite_url(&identity.application_id));
                        view.checked_token = Some(checked);
                        view.choices = DiscordChoices::default();
                        view.set_status("setup-token-valid");
                        view.step = Step::Invite;
                        view.start_invite_poll(window, cx);
                        view.load_choices(None, window, cx);
                    }
                    Err(failure) => view.set_status(failure.key()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// While staff invite the bot, look for its servers every few seconds.
    fn start_invite_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.poll.is_some() {
            return;
        }
        let poll = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let keep_polling = this
                    .update_in(cx, |view, window, cx| {
                        let waiting = view.step == Step::Invite && view.choices.servers.is_empty();
                        if waiting {
                            view.load_choices(None, window, cx);
                        }
                        waiting
                    })
                    .unwrap_or(false);
                if !keep_polling {
                    break;
                }
            }
        });
        self.poll = Some(poll);
    }

    /// Reads the bot's servers, and the forums on `server` (the chosen or
    /// first server when `None`).
    fn load_choices(
        &mut self,
        server: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(setup) = self.setup.clone() else {
            return;
        };
        let wanted = server.unwrap_or_else(|| self.server_id.clone());
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { setup_checks::discord_choices(setup.as_ref(), &wanted) })
                .await;
            this.update_in(cx, |view, window, cx| {
                match result {
                    Ok(choices) => view.apply_choices(choices, window, cx),
                    Err(failure) => view.set_status(failure.key()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply_choices(
        &mut self,
        choices: DiscordChoices,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let first_servers = self.choices.servers.is_empty() && !choices.servers.is_empty();
        let known = choices
            .servers
            .iter()
            .any(|server| server.id == self.server_id);
        if !known && let Some(first) = &choices.server_id {
            self.server_id = first.clone();
            self.set_input(&self.server_input.clone(), first.clone(), window, cx);
        }
        self.choices = choices;
        if self.choices.servers.is_empty() {
            // Not on any server yet: send staff to the invite, once.
            if !self.invite_opened
                && let Some(url) = &self.invite_url
            {
                cx.open_url(url);
                self.invite_opened = true;
            }
        } else if self.step == Step::Invite && first_servers {
            self.set_status("setup-servers-loaded");
            self.step = Step::Discord;
        }
        self.refresh_pickers(window, cx);
    }

    fn set_input(
        &self,
        input: &Entity<InputState>,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input.update(cx, |input, cx| input.set_value(value, window, cx));
    }

    fn pick_server(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if id == self.server_id {
            return;
        }
        self.server_id = id.clone();
        self.forum_id.clear();
        self.supplier_forum_id.clear();
        self.forum_verified = None;
        self.permission_missing = false;
        self.choices.forums.clear();
        self.choices.server_id = None;
        self.set_input(&self.server_input.clone(), id.clone(), window, cx);
        self.set_input(&self.forum_input.clone(), String::new(), window, cx);
        self.refresh_pickers(window, cx);
        if !id.is_empty() {
            self.load_choices(Some(id), window, cx);
        }
        cx.notify();
    }

    fn pick_forum(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if id == self.forum_id {
            return;
        }
        self.forum_id = id.clone();
        self.forum_verified = None;
        self.permission_missing = false;
        self.set_input(&self.forum_input.clone(), id.clone(), window, cx);
        if !id.is_empty() {
            self.check_forum(false, window, cx);
        }
        cx.notify();
    }

    /// Checks the bot's permissions in the chosen forum; with `then_next`,
    /// goes on to the next step when they suffice.
    fn check_forum(&mut self, then_next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setup) = self.setup.clone() else {
            self.set_status(CheckFailure::DiscordUnavailable.key());
            return;
        };
        let (server_id, forum_id) = (self.server_id.clone(), self.forum_id.clone());
        self.set_status("setup-checking");
        cx.spawn_in(window, async move |this, cx| {
            let (server, forum) = (server_id.clone(), forum_id.clone());
            let result = cx
                .background_executor()
                .spawn(
                    async move { setup_checks::check_proof_forum(setup.as_ref(), &server, &forum) },
                )
                .await;
            this.update(cx, |view, cx| {
                // Staff may have picked something else meanwhile.
                if view.server_id == server_id && view.forum_id == forum_id {
                    match result {
                        Ok(()) => {
                            view.forum_verified = Some((server_id, forum_id));
                            view.permission_missing = false;
                            view.set_status("setup-permissions-ok");
                            if then_next && view.step == Step::Discord {
                                view.status = None;
                                view.step = Step::Supplier;
                            }
                        }
                        Err(failure) => {
                            view.permission_missing = failure == CheckFailure::PermissionsMissing;
                            view.set_status(failure.key());
                        }
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Fills the pickers from the loaded choices, keeping the chosen ids (an
    /// id Discord didn't list stays, shown by itself).
    fn refresh_pickers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let forums: Vec<Choice> = self
            .choices
            .forums
            .iter()
            .map(|forum| Choice {
                id: forum.id.clone(),
                title: forum.name.clone().into(),
            })
            .collect();
        let mut supplier = vec![Choice {
            id: String::new(),
            title: cx.t("settings-supplier-forum-none"),
        }];
        supplier.extend(forums.clone());
        let fill = |picker: &Picker,
                    items: Vec<Choice>,
                    value: &str,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            picker.update(cx, |picker, cx| {
                picker.set_items(items, window, cx);
                picker.set_selected_value(&value.to_owned(), window, cx);
            });
        };
        fill(
            &self.server_picker,
            with_current(servers, &self.server_id),
            &self.server_id,
            window,
            cx,
        );
        fill(
            &self.forum_picker,
            with_current(forums, &self.forum_id),
            &self.forum_id,
            window,
            cx,
        );
        fill(
            &self.supplier_picker,
            with_current(supplier, &self.supplier_forum_id),
            &self.supplier_forum_id,
            window,
            cx,
        );
    }

    /// "Simpan dan mulai": the folders and the whole Discord connection are
    /// checked, with the checks Pengaturan runs, before anything is saved.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.proof_folder.clone() else {
            self.set_status(CheckFailure::FolderRequired.key());
            return;
        };
        let token = self.typed_token(cx);
        let supplier_forum = self.supplier_forum_id.clone();
        if self.supplier_folder.is_some() != !supplier_forum.is_empty() {
            self.set_status("supplier-settings-required");
            return;
        }
        let (time_zone, photo_intake) = load_existing_settings()
            .map(|settings| (settings.time_zone, settings.photo_intake))
            .unwrap_or_default();
        let mut settings = Settings {
            proof_folder: folder,
            server_id: self.server_id.clone(),
            category_id: None,
            proof_forum_id: self.forum_id.clone(),
            time_zone,
            start_on_boot: self.start_on_boot,
            photo_intake,
            supplier: None,
        };
        settings.set_supplier(
            self.supplier_folder.clone(),
            Some(supplier_forum.clone()).filter(|forum| !forum.is_empty()),
        );
        if let Err(notice) = setup_checks::check_folders(&settings) {
            self.status = Some(Message::from(&notice));
            self.status_severity = Severity::Error;
            return;
        }
        let Some(setup) = self.setup.clone() else {
            self.set_status(CheckFailure::DiscordUnavailable.key());
            return;
        };
        let connection = DiscordConnection {
            token: token.clone(),
            server_id: settings.server_id.clone(),
            proof_forum_id: settings.proof_forum_id.clone(),
            supplier_proof_forum_id: supplier_forum,
        };
        self.busy = true;
        self.set_status("setup-checking");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    setup_checks::check_discord_connection(setup.as_ref(), &connection)
                })
                .await;
            this.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(category_id) => {
                        settings.category_id = category_id;
                        view.finish_save(&settings, &token, cx);
                    }
                    Err(failure) => view.set_status(failure.key()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn finish_save(&mut self, settings: &Settings, token: &str, cx: &mut Context<Self>) {
        warehouse_delivery_proof::activity_log::redact(token);
        let result = (|| -> Result<(), String> {
            let boot = crate::start_on_boot::system()?;
            boot.set_enabled(self.start_on_boot)?;
            settings.save(&settings::settings_path())?;
            self.store.set(token)
        })();
        match result {
            Ok(()) => {
                self.set_status("setup-saved");
                cx.emit(SetupCompleted);
            }
            Err(_) => self.set_status("setup-save-error"),
        }
    }

    fn open_invite(&self, cx: &mut Context<Self>) {
        if let Some(url) = &self.invite_url {
            cx.open_url(url);
        }
    }

    fn folder_line(&self, folder: &Option<PathBuf>, unset_key: &str, cx: &App) -> Label {
        Label::new(
            folder
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| cx.t(unset_key).to_string()),
        )
    }

    fn step_content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let _ = window;
        match self.step {
            Step::Language => v_flex()
                .gap_3()
                .child(h_flex().gap_2().children(Language::ALL.map(|language| {
                    Button::new(SharedString::from(format!(
                        "setup-language-{}",
                        language.code()
                    )))
                    .label(cx.t(language.name_key()))
                    .selected(self.language == language)
                    .outline()
                    .on_click(move |_, _, cx| {
                        crate::shell::set_language(language, cx);
                    })
                })))
                .into_any_element(),
            Step::Folder => v_flex()
                .gap_3()
                .child(self.folder_line(&self.proof_folder, "setup-no-folder", cx))
                .child(
                    Button::new("choose-proof-folder")
                        .label(cx.t("setup-choose-folder"))
                        .on_click(cx.listener(|view, _, _, cx| view.choose_folder(false, cx))),
                )
                .into_any_element(),
            Step::Token => v_flex()
                .gap_3()
                .child(Input::new(&self.token).mask_toggle())
                .child(
                    Button::new("check-token")
                        .primary()
                        .label(cx.t("setup-check-token"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|view, _, window, cx| {
                            if !view.busy {
                                view.check_token(window, cx);
                            }
                        })),
                )
                .into_any_element(),
            Step::Invite => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-private-bot-help")))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("open-invite")
                                .primary()
                                .label(cx.t("setup-open-invite"))
                                .on_click(cx.listener(|view, _, _, cx| view.open_invite(cx))),
                        )
                        .child(
                            Button::new("check-invite")
                                .label(cx.t("setup-check-again"))
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.load_choices(None, window, cx)
                                })),
                        ),
                )
                .into_any_element(),
            Step::Discord => {
                let ids_open = self.ids_open;
                v_flex()
                    .gap_3()
                    .child(Label::new(cx.t("setup-server-label")))
                    .child(
                        Select::new(&self.server_picker)
                            .placeholder(cx.t("setup-server-placeholder"))
                            .w(px(360.)),
                    )
                    .child(Label::new(cx.t("setup-forum-label")))
                    .child(
                        Select::new(&self.forum_picker)
                            .placeholder(cx.t("setup-forum-placeholder"))
                            .w(px(360.)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("setup-invite-another")
                                    .label(cx.t("setup-invite-another"))
                                    .on_click(cx.listener(|view, _, _, cx| view.open_invite(cx))),
                            )
                            .children(self.permission_missing.then(|| {
                                Button::new("setup-reinvite")
                                    .label(cx.t("setup-invite-again"))
                                    .on_click(cx.listener(|view, _, _, cx| view.open_invite(cx)))
                            })),
                    )
                    .child(
                        Button::new("setup-toggle-ids")
                            .ghost()
                            .label(if ids_open {
                                cx.t("setup-hide-ids")
                            } else {
                                cx.t("setup-show-ids")
                            })
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.ids_open = !view.ids_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        Collapsible::new().open(ids_open).content(
                            v_flex()
                                .gap_2()
                                .child(Input::new(&self.server_input))
                                .child(Input::new(&self.forum_input)),
                        ),
                    )
                    .into_any_element()
            }
            Step::Supplier => v_flex()
                .gap_3()
                .child(self.folder_line(&self.supplier_folder, "supplier-folder-unset", cx))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("choose-supplier-folder")
                                .label(cx.t("supplier-folder-choose"))
                                .on_click(
                                    cx.listener(|view, _, _, cx| view.choose_folder(true, cx)),
                                ),
                        )
                        .children(self.supplier_folder.is_some().then(|| {
                            Button::new("clear-supplier-folder")
                                .ghost()
                                .label(cx.t("setup-supplier-skip"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.supplier_folder = None;
                                    cx.notify();
                                }))
                        })),
                )
                .child(Label::new(cx.t("settings-supplier-forum")))
                .child(
                    Select::new(&self.supplier_picker)
                        .placeholder(cx.t("settings-supplier-forum-none"))
                        .w(px(360.)),
                )
                .into_any_element(),
            Step::Start => v_flex()
                .gap_3()
                .child(
                    Button::new("setup-start-on-boot")
                        .label(if self.start_on_boot {
                            cx.t("setup-start-enabled")
                        } else {
                            cx.t("setup-start-disabled")
                        })
                        .outline()
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.start_on_boot = !view.start_on_boot;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        }
    }
}

impl Render for SetupView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items =
            Step::ALL.map(|step| StepperItem::new().child(Label::new(cx.t(step.title_key()))));
        let help_key = match self.step {
            Step::Language => "setup-language-help",
            Step::Folder => "setup-folder-help",
            Step::Token => "setup-token-help",
            Step::Invite => "setup-invite-help",
            Step::Discord => "setup-server-help",
            Step::Supplier => "setup-supplier-help",
            Step::Start => "setup-start-help",
        };
        let content = self.step_content(window, cx);
        let status = self.status.as_ref().map(|status| {
            let text = cx.message(status);
            let id = "setup-status";
            match self.status_severity {
                Severity::Error => Alert::error(id, text),
                Severity::Success => Alert::success(id, text),
                Severity::Info => Alert::info(id, text),
            }
        });
        v_flex()
            .size_full()
            .p_6()
            .gap_4()
            .child(Label::new(cx.t("setup-heading")).text_xl())
            .child(
                Stepper::new("setup-steps")
                    .selected_index(self.step.index())
                    .items(items),
            )
            .child(
                div()
                    .id("setup-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .gap_3()
                            .child(Label::new(cx.t(self.step.title_key())).text_lg())
                            .child(Label::new(cx.t(help_key)).text_color(Severity::Info.color(cx)))
                            .child(content),
                    ),
            )
            .children(status)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("setup-back")
                            .label(cx.t("setup-back"))
                            .disabled(self.step == Step::Language || self.busy)
                            .on_click(cx.listener(|view, _, _, cx| view.go_back(cx))),
                    )
                    .child(
                        Button::new("setup-next")
                            .primary()
                            .label(if self.step.is_last() {
                                cx.t("setup-save")
                            } else {
                                cx.t("setup-next")
                            })
                            .disabled(self.busy)
                            .on_click(cx.listener(|view, _, window, cx| view.go_next(window, cx))),
                    ),
            )
    }
}

fn load_existing_settings() -> Option<Settings> {
    Settings::load(&settings::settings_path()).ok()
}

#[cfg(test)]
mod tests {
    use super::{Advance, Progress, Step, advance};

    fn ready() -> Progress {
        Progress {
            proof_folder: true,
            token_typed: true,
            token_checked: true,
            servers_found: true,
            server_chosen: true,
            forum_chosen: true,
            forum_verified: true,
            supplier_folder: false,
            supplier_forum: false,
        }
    }

    #[test]
    fn steps_run_in_one_order_and_stop_at_both_ends() {
        assert_eq!(Step::Language.previous(), Step::Language);
        assert_eq!(Step::Start.next(), Step::Start);
        for pair in Step::ALL.windows(2) {
            assert_eq!(pair[0].next(), pair[1]);
            assert_eq!(pair[1].previous(), pair[0]);
        }
        assert!(Step::Start.is_last());
        assert_eq!(Step::ALL.iter().filter(|step| step.is_last()).count(), 1);
    }

    #[test]
    fn the_language_step_always_advances() {
        assert_eq!(advance(Step::Language, &Progress::default()), Advance::Go);
    }

    #[test]
    fn the_folder_step_needs_a_proof_folder() {
        assert_eq!(
            advance(Step::Folder, &Progress::default()),
            Advance::Blocked("setup-folder-required")
        );
        assert_eq!(advance(Step::Folder, &ready()), Advance::Go);
    }

    #[test]
    fn the_token_step_checks_a_typed_token_and_refuses_an_empty_one() {
        let mut progress = Progress::default();
        assert_eq!(
            advance(Step::Token, &progress),
            Advance::Blocked("setup-token-required")
        );
        progress.token_typed = true;
        assert_eq!(advance(Step::Token, &progress), Advance::CheckToken);
        progress.token_checked = true;
        assert_eq!(advance(Step::Token, &progress), Advance::Go);
    }

    #[test]
    fn the_invite_step_waits_for_a_server() {
        let mut progress = ready();
        progress.servers_found = false;
        assert_eq!(
            advance(Step::Invite, &progress),
            Advance::Blocked("setup-invite-pending")
        );
        assert_eq!(advance(Step::Invite, &ready()), Advance::Go);
    }

    #[test]
    fn the_discord_step_needs_a_server_and_a_forum_whose_permissions_were_checked() {
        let mut progress = ready();
        progress.forum_verified = false;
        assert_eq!(advance(Step::Discord, &progress), Advance::CheckForum);
        progress.forum_chosen = false;
        assert_eq!(
            advance(Step::Discord, &progress),
            Advance::Blocked("setup-fields-required")
        );
        progress.forum_chosen = true;
        progress.server_chosen = false;
        assert_eq!(
            advance(Step::Discord, &progress),
            Advance::Blocked("setup-fields-required")
        );
        assert_eq!(advance(Step::Discord, &ready()), Advance::Go);
    }

    #[test]
    fn the_supplier_archive_is_both_parts_or_neither() {
        let mut progress = ready();
        assert_eq!(advance(Step::Supplier, &progress), Advance::Go);
        progress.supplier_folder = true;
        assert_eq!(
            advance(Step::Supplier, &progress),
            Advance::Blocked("supplier-settings-required")
        );
        progress.supplier_forum = true;
        assert_eq!(advance(Step::Supplier, &progress), Advance::Go);
        progress.supplier_folder = false;
        assert_eq!(
            advance(Step::Supplier, &progress),
            Advance::Blocked("supplier-settings-required")
        );
    }

    #[test]
    fn the_last_step_saves() {
        assert_eq!(advance(Step::Start, &ready()), Advance::Save);
    }
}
