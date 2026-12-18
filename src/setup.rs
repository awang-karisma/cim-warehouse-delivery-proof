//! First-run setup and settings persistence.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::PathPromptOptions;
use gpui_kit::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::stepper::{Stepper, StepperItem};
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::credentials::{CredentialStore, KeyringCredentialStore};
use warehouse_delivery_proof::proof_forum::discord::DiscordProofForum;
use warehouse_delivery_proof::proof_forum::{
    BotIdentity, DiscordCategory, DiscordServer, PermissionReport, ProofForumCandidate, SetupForum,
    bot_invite_url,
};

use crate::i18n::{Language, Message};
use crate::shell::Translate;
use warehouse_delivery_proof::settings::{self, Settings};

const STEP_COUNT: usize = 6;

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
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        first_run: bool,
        window_handle: gpui::AnyWindowHandle,
    ) -> Self {
        if first_run {
            let setup = cx.new(|cx| SetupView::new(window, cx));
            cx.subscribe(&setup, move |root, _, _: &SetupCompleted, cx| {
                if let Ok(main) = cx.update_window(window_handle, |_, window, cx| {
                    cx.new(|cx| crate::shell::main_window::MainWindow::new(window, cx))
                }) {
                    let main_for_settings = main.clone();
                    cx.subscribe(
                        &main_for_settings,
                        move |root, _, _: &crate::shell::main_window::OpenSettings, cx| {
                            if let Ok(setup) = cx.update_window(window_handle, |_, window, cx| {
                                cx.new(|cx| SetupView::new(window, cx))
                            }) {
                                root.setup = Some(setup);
                                root.main = None;
                                cx.notify();
                            }
                        },
                    )
                    .detach();
                    root.setup = None;
                    root.main = Some(main);
                }
                cx.notify();
            })
            .detach();
            Self {
                setup: Some(setup),
                main: None,
            }
        } else {
            let main = cx.new(|cx| crate::shell::main_window::MainWindow::new(window, cx));
            cx.subscribe(
                &main,
                move |root, _, _: &crate::shell::main_window::OpenSettings, cx| {
                    if let Ok(setup) = cx.update_window(window_handle, |_, window, cx| {
                        cx.new(|cx| SetupView::new(window, cx))
                    }) {
                        root.setup = Some(setup);
                        root.main = None;
                        cx.notify();
                    }
                },
            )
            .detach();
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

pub struct SetupView {
    step: usize,
    language: Language,
    proof_folder: Option<PathBuf>,
    token: Entity<InputState>,
    server_id: Entity<InputState>,
    forum_id: Entity<InputState>,
    selected_server: Option<DiscordServer>,
    servers: Vec<DiscordServer>,
    categories: Vec<DiscordCategory>,
    selected_category: Option<DiscordCategory>,
    forums: Vec<ProofForumCandidate>,
    selected_forum: Option<ProofForumCandidate>,
    identity: Option<BotIdentity>,
    permission: Option<PermissionReport>,
    invite_url: Option<String>,
    checked_token: Option<String>,
    poll: Option<Task<()>>,
    start_on_boot: bool,
    status: Option<Message>,
    store: Arc<dyn CredentialStore>,
    setup: Option<Arc<dyn SetupForum>>,
}

impl SetupView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let defaults = load_existing_settings();
        let saved_token = KeyringCredentialStore
            .get()
            .ok()
            .flatten()
            .unwrap_or_default();
        let token = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Discord bot token")
                .default_value(saved_token)
        });
        let server_id = cx.new(|cx| {
            InputState::new(window, cx).default_value(
                defaults
                    .as_ref()
                    .map(|s| s.server_id.clone())
                    .unwrap_or_default(),
            )
        });
        let forum_id = cx.new(|cx| {
            InputState::new(window, cx).default_value(
                defaults
                    .as_ref()
                    .map(|s| s.proof_forum_id.clone())
                    .unwrap_or_default(),
            )
        });
        Self {
            step: 0,
            language: crate::i18n::system_language(),
            proof_folder: defaults.map(|s| s.proof_folder),
            token,
            server_id,
            forum_id,
            selected_server: None,
            servers: Vec::new(),
            categories: Vec::new(),
            selected_category: None,
            forums: Vec::new(),
            selected_forum: None,
            identity: None,
            permission: None,
            invite_url: None,
            checked_token: None,
            poll: None,
            start_on_boot: true,
            status: None,
            store: Arc::new(KeyringCredentialStore),
            setup: None,
        }
    }

    fn set_status(&mut self, key: &'static str) {
        self.status = Some(Message::new(key));
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.t("setup-folder-picker")),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                this.update(cx, |view, cx| {
                    view.proof_folder = paths.into_iter().next();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn check_token(&mut self, cx: &mut Context<Self>) {
        let token = self.token.read(cx).value().to_string();
        if token.trim().is_empty() {
            self.set_status("setup-token-required");
            cx.notify();
            return;
        }
        let forum = Arc::new(DiscordProofForum::new(&token, "", ""));
        let identity_for_setup = forum.clone();
        self.setup = Some(forum);
        let checked_token = token.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { identity_for_setup.bot_identity() })
                .await;
            this.update(cx, |view, cx| {
                match result {
                    Ok(identity) => {
                        view.identity = Some(identity.clone());
                        view.invite_url = Some(bot_invite_url(&identity.application_id));
                        view.set_status("setup-token-valid");
                        view.step = 3;
                        view.checked_token = Some(checked_token.clone());
                        view.start_invite_poll(cx);
                        view.load_servers(cx);
                    }
                    Err(_) => view.set_status("setup-token-invalid"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn start_invite_poll(&mut self, cx: &mut Context<Self>) {
        if self.poll.is_some() {
            return;
        }
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let keep_polling = this
                    .update(cx, |view, cx| {
                        if view.step != 3 {
                            return false;
                        }
                        view.load_servers(cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep_polling {
                    break;
                }
            }
        });
        self.poll = Some(poll);
    }

    fn load_servers(&mut self, cx: &mut Context<Self>) {
        let Some(setup) = self.setup.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let servers = setup.list_servers()?;
                    let server = servers.first().cloned();
                    let categories = match &server {
                        Some(server) => setup.list_categories(&server.id)?,
                        None => Vec::new(),
                    };
                    let category = categories.first().cloned();
                    let forums = match &server {
                        Some(server) => setup.list_proof_forums(
                            &server.id,
                            category.as_ref().map(|c| c.id.as_str()),
                        )?,
                        None => Vec::new(),
                    };
                    let forum = forums.first().cloned();
                    let permission = match (&server, &forum) {
                        (Some(server), Some(forum)) => {
                            Some(setup.check_permissions(&server.id, &forum.id)?)
                        }
                        _ => None,
                    };
                    Ok::<_, warehouse_delivery_proof::proof_forum::ProofForumError>((
                        servers, server, categories, category, forums, forum, permission,
                    ))
                })
                .await;
            this.update(cx, |view, cx| {
                match result {
                    Ok((servers, server, categories, category, forums, forum, permission)) => {
                        view.servers = servers;
                        view.selected_server = server;
                        view.categories = categories;
                        view.selected_category = category;
                        view.forums = forums;
                        view.selected_forum = forum;
                        view.permission = permission;
                        view.set_status("setup-servers-loaded");
                        if !view.servers.is_empty() {
                            view.step = 4;
                        }
                    }
                    Err(_) => view.set_status("setup-discord-error"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn check_selected_forum(&mut self, cx: &mut Context<Self>) {
        let (Some(setup), Some(server), Some(forum)) = (
            self.setup.clone(),
            self.selected_server.clone(),
            self.selected_forum.clone(),
        ) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { setup.check_permissions(&server.id, &forum.id) })
                .await;
            this.update(cx, |view, cx| {
                if let Ok(permission) = result {
                    view.permission = Some(permission);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.proof_folder.clone() else {
            self.set_status("setup-folder-required");
            cx.notify();
            return;
        };
        let server_id = self
            .selected_server
            .as_ref()
            .map(|server| server.id.clone())
            .unwrap_or_else(|| self.server_id.read(cx).value().to_string());
        let forum_id = self
            .selected_forum
            .as_ref()
            .map(|forum| forum.id.clone())
            .unwrap_or_else(|| self.forum_id.read(cx).value().to_string());
        let token = self.token.read(cx).value().to_string();
        if server_id.trim().is_empty() || forum_id.trim().is_empty() || token.trim().is_empty() {
            self.set_status("setup-fields-required");
            cx.notify();
            return;
        }
        if self.checked_token.as_deref() != Some(token.as_str()) {
            self.set_status("setup-token-invalid");
            cx.notify();
            return;
        }
        if self.selected_forum.is_some()
            && !self
                .permission
                .as_ref()
                .is_some_and(|report| report.sufficient())
        {
            self.set_status("setup-permissions-missing");
            cx.notify();
            return;
        }
        let path = settings::settings_path();
        let result = (|| -> Result<(), String> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let boot = crate::start_on_boot::system()?;
            boot.set_enabled(self.start_on_boot)?;
            let json = serde_json::json!({
                "proof_folder": folder,
                "server_id": server_id,
                "category_id": self.selected_category.as_ref().map(|category| category.id.clone()),
                "proof_forum_id": forum_id,
                "time_zone": "Asia/Makassar",
                "start_on_boot": self.start_on_boot
            });
            std::fs::write(
                &path,
                serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            self.store.set(&token)
        })();
        match result {
            Ok(()) => {
                self.set_status("setup-saved");
                cx.emit(SetupCompleted);
            }
            Err(_) => self.set_status("setup-save-error"),
        }
        cx.notify();
    }

    fn step_content(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.step {
            0 => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-language-help")))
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
            1 => v_flex()
                .gap_3()
                .child(Label::new(
                    self.proof_folder
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| cx.t("setup-no-folder").to_string()),
                ))
                .child(
                    Button::new("choose-proof-folder")
                        .label(cx.t("setup-choose-folder"))
                        .on_click(cx.listener(|view, _, _, cx| view.choose_folder(cx))),
                )
                .into_any_element(),
            2 => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-token-help")))
                .child(Input::new(&self.token).mask_toggle())
                .child(
                    Button::new("check-token")
                        .primary()
                        .label(cx.t("setup-check-token"))
                        .on_click(cx.listener(|view, _, _, cx| view.check_token(cx))),
                )
                .into_any_element(),
            3 => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-invite-help")))
                .child(Label::new(cx.t("setup-private-bot-help")))
                .children(self.invite_url.as_ref().map(|url| Label::new(url.clone())))
                .child(
                    Button::new("open-invite")
                        .label(cx.t("setup-open-invite"))
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Some(url) = &view.invite_url {
                                cx.open_url(url);
                            }
                        })),
                )
                .child(
                    Button::new("check-invite")
                        .label(cx.t("setup-check-again"))
                        .on_click(cx.listener(|view, _, _, cx| view.load_servers(cx))),
                )
                .into_any_element(),
            4 => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-server-help")))
                .child(
                    Button::new("setup-invite-another")
                        .label(cx.t("setup-invite-another"))
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Some(url) = &view.invite_url {
                                cx.open_url(url);
                            }
                        })),
                )
                .children(self.identity.as_ref().map(|identity| {
                    Label::new(format!(
                        "{}: {}",
                        cx.t("setup-bot-application"),
                        identity.application_id
                    ))
                }))
                .child(Label::new(cx.t("setup-server-label")))
                .child(
                    h_flex()
                        .gap_2()
                        .children(self.servers.iter().cloned().map(|server| {
                            let selected = self.selected_server.as_ref() == Some(&server);
                            Button::new(SharedString::from(format!("server-{}", server.id)))
                                .label(server.name.clone())
                                .selected(selected)
                                .outline()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.selected_server = Some(server.clone());
                                    cx.notify();
                                }))
                        })),
                )
                .child(Label::new(cx.t("setup-category-label")))
                .child(
                    h_flex()
                        .gap_2()
                        .children(self.categories.iter().cloned().map(|category| {
                            let selected = self.selected_category.as_ref() == Some(&category);
                            Button::new(SharedString::from(format!("category-{}", category.id)))
                                .label(category.name.clone())
                                .selected(selected)
                                .outline()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.selected_category = Some(category.clone());
                                    cx.notify();
                                }))
                        })),
                )
                .child(Label::new(cx.t("setup-forum-label")))
                .child(
                    h_flex()
                        .gap_2()
                        .children(self.forums.iter().cloned().map(|forum| {
                            let selected = self.selected_forum.as_ref() == Some(&forum);
                            Button::new(SharedString::from(format!("forum-{}", forum.id)))
                                .label(forum.name.clone())
                                .selected(selected)
                                .outline()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.selected_forum = Some(forum.clone());
                                    view.check_selected_forum(cx);
                                }))
                        })),
                )
                .child(Input::new(&self.server_id))
                .child(Input::new(&self.forum_id))
                .children((!self.categories.is_empty()).then(|| {
                    Label::new(format!(
                        "{}: {}",
                        cx.t("setup-categories-found"),
                        self.categories.len()
                    ))
                }))
                .children((!self.forums.is_empty()).then(|| {
                    Label::new(format!(
                        "{}: {}",
                        cx.t("setup-forums-found"),
                        self.forums.len()
                    ))
                }))
                .children(self.permission.as_ref().map(|permission| {
                    Label::new(if permission.sufficient() {
                        cx.t("setup-permissions-ok")
                    } else {
                        cx.t("setup-permissions-missing")
                    })
                }))
                .children(
                    self.permission
                        .as_ref()
                        .filter(|permission| !permission.sufficient())
                        .map(|_| {
                            Button::new("setup-reinvite")
                                .label(cx.t("setup-invite-again"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    if let Some(url) = &view.invite_url {
                                        cx.open_url(url);
                                    }
                                }))
                        }),
                )
                .into_any_element(),
            _ => v_flex()
                .gap_3()
                .child(Label::new(cx.t("setup-start-help")))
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = [
            "setup-step-language",
            "setup-step-folder",
            "setup-step-token",
            "setup-step-invite",
            "setup-step-discord",
            "setup-step-start",
        ]
        .map(|key| StepperItem::new().child(Label::new(cx.t(key))));
        v_flex()
            .size_full()
            .p_6()
            .gap_5()
            .child(Label::new(cx.t("setup-heading")).text_xl())
            .child(
                Stepper::new("setup-steps")
                    .selected_index(self.step)
                    .items(items),
            )
            .child(
                GroupBox::new()
                    .title(Label::new(cx.t("setup-current-step")))
                    .child(self.step_content(cx)),
            )
            .children(
                self.status
                    .as_ref()
                    .map(|status| Label::new(cx.message(status)).text_color(cx.theme().danger)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("setup-back")
                            .label(cx.t("setup-back"))
                            .disabled(self.step == 0)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.step = view.step.saturating_sub(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("setup-next")
                            .primary()
                            .label(if self.step + 1 == STEP_COUNT {
                                cx.t("setup-save")
                            } else {
                                cx.t("setup-next")
                            })
                            .on_click(cx.listener(|view, _, _, cx| {
                                if view.step + 1 == STEP_COUNT {
                                    view.save(cx);
                                } else {
                                    view.step += 1;
                                    cx.notify();
                                }
                            })),
                    ),
            )
    }
}

fn load_existing_settings() -> Option<Settings> {
    Settings::load(&settings::settings_path()).ok()
}
