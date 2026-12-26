//! The GPUI Kit shell: tray icon, main window and app lifetime.
//!
//! The tray owns the app's lifetime: closing the window only hides the app to
//! the tray, and "Quit" in the tray menu is the only way to exit
//! (`QuitMode::Explicit`). Patterns from
//! `.scratch/delivery-proof/prototype-tray-heic-findings.md`.

mod attention;
pub(crate) mod main_window;
mod page;
mod status_bar;
mod tray;
mod uploads;
mod window_state;

pub(crate) use uploads::{UploadKind, uploader};

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Global, PromptLevel, QuitMode, SharedString, TitlebarOptions,
    Window, WindowOptions,
};

use crate::build_info::DISPLAY_NAME;
use crate::i18n::{Language, Message, Translator, system_language};
use crate::preferences::{self, Preferences};
use warehouse_delivery_proof::notice::Notice;

pub struct Options {
    /// Start with only the tray icon, no window (start-on-boot).
    pub start_hidden: bool,
}

/// Runs the app until "Quit" is chosen in the tray.
pub fn run(options: Options) {
    let preferences_path = preferences::default_path();
    let preferences = preferences_path
        .as_deref()
        .map(Preferences::load)
        .unwrap_or_default();
    let language = preferences.language.unwrap_or_else(system_language);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets) // without it, components' icons render blank
        .run(move |cx| {
            // Windows names a toast after the app's identity; without one it
            // shows "Windows PowerShell". Linux uses the name.
            cx.set_app_identity(env!("CARGO_PKG_NAME"), DISPLAY_NAME);
            gpui_kit::init(cx);
            // GPUI keeps one handler and GPUI Kit's own, set by `init`, only
            // knows its in-app toasts, so ours replaces it (see `attention`).
            cx.on_system_notification_response(|response, cx| {
                if let Some(page) = attention::page_for_notification(&response.tag) {
                    request_page(page, cx);
                }
            });
            crate::deliveries::table_view::bind_keys(cx);
            gpui_kit::component::set_locale(language.code());
            cx.set_quit_mode(QuitMode::Explicit); // closing the window no longer quits
            cx.bind_keys(page::key_bindings());
            cx.bind_keys(status_bar::key_bindings());
            cx.set_global(I18n(Translator::new(language)));
            cx.set_global(Shell {
                window: None,
                opening: false,
                preferences_path,
                last_error: None,
                upload_problems: Default::default(),
                organizer_attention: false,
                held_photos: Vec::new(),
                folder_attention: Default::default(),
                identity_attention: [false; 2],
                identity_state: Default::default(),
                attention_scan_running: false,
                identity_revision: [0; 2],
                organizer_revision: 0,
                notification_gate: attention::NotificationGate::default(),
                pending_modal: attention::PendingModal::default(),
                window_state: Default::default(),
                requested_page: None,
            });
            cx.on_app_quit(|cx| {
                window_state::save_now(cx);
                async {}
            })
            .detach();
            cx.on_window_closed(|cx, closed| {
                let shell = cx.global_mut::<Shell>();
                if shell.window.is_some_and(|w| w.window_id() == closed) {
                    shell.window = None;
                }
            })
            .detach();

            tray::start(cx);
            uploads::start(cx);
            refresh_attention(options.start_hidden, cx);
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(300))
                        .await;
                    cx.update(|cx| {
                        refresh_attention(true, cx);
                    });
                }
            })
            .detach();
            if !options.start_hidden {
                show_window(cx);
            }
        });
}

/// The active translation, read by every view when it renders.
struct I18n(Translator);

impl Global for I18n {}

/// Shell state that outlives the window.
struct Shell {
    /// A page asked for by a click on a notification, taken by the main window.
    requested_page: Option<page::Page>,
    window: Option<AnyWindowHandle>,
    /// A window is being opened; ignore further "show" requests until it is.
    opening: bool,
    preferences_path: Option<PathBuf>,
    /// The last error to show in the window, e.g. the language choice not saving.
    last_error: Option<Message>,
    /// Why uploads stopped, per archive, when staff must fix it (a rejected
    /// token, a missing permission, a deleted Proof Forum…). Shown in the
    /// window and the tray tooltip until a pass of that archive succeeds.
    upload_problems: uploads::UploadProblems,
    organizer_attention: bool,
    /// Held photos waiting for staff, for the Perlu Perhatian page.
    held_photos: Vec<crate::attention_items::HeldItem>,
    /// Each archive's folders and Unplaced Photos, indexed by
    /// [`UploadKind::index`].
    folder_attention: [warehouse_delivery_proof::upload_engine::FolderAttention; 2],
    /// Customer and Supplier identity attention, indexed by
    /// [`UploadKind::index`]; neither affects the other.
    identity_attention: [bool; 2],
    identity_state: [attention::IdentityState; 2],
    attention_scan_running: bool,
    identity_revision: [u64; 2],
    organizer_revision: u64,
    notification_gate: attention::NotificationGate,
    pending_modal: attention::PendingModal,
    window_state: window_state::Tracked,
}

impl Global for Shell {}

/// UI text in the active language. `cx.t("key")` for a catalog message without
/// arguments, `cx.message(&msg)` for a [`Message`] with arguments.
pub trait Translate {
    fn t(&self, key: &str) -> SharedString;
    fn message(&self, message: &Message) -> SharedString;
}

impl Translate for App {
    fn t(&self, key: &str) -> SharedString {
        self.global::<I18n>().0.t(key).into()
    }

    fn message(&self, message: &Message) -> SharedString {
        self.global::<I18n>().0.format(message).into()
    }
}

/// The active language.
pub fn language(cx: &App) -> Language {
    cx.global::<I18n>().0.language()
}

/// Switches the window and tray text to `language` right away and remembers
/// the choice for the next start.
pub fn set_language(language: Language, cx: &mut App) {
    if self::language(cx) == language {
        return;
    }
    cx.global_mut::<I18n>().0.set_language(language);
    gpui_kit::component::set_locale(language.code());

    let shell = cx.global_mut::<Shell>();
    shell.last_error = None;
    if let Some(path) = shell.preferences_path.clone() {
        let mut preferences = Preferences::load(&path);
        preferences.language = Some(language);
        if let Err(err) = preferences.save(&path) {
            eprintln!("{}", err.message());
            shell.last_error = Some(err.message());
        }
    }

    tray::retranslate(cx);
    cx.refresh_windows();
}

/// Records why uploads of one archive stopped (`None` once a pass succeeds)
/// and updates the window and tray tooltip.
fn set_upload_problem(kind: UploadKind, problem: Option<Notice>, cx: &mut App) {
    let slot = &mut cx.global_mut::<Shell>().upload_problems[kind.index()];
    if *slot == problem {
        return;
    }
    *slot = problem;
    // Deferred: this runs while an `Uploader` is being updated, and the
    // tooltip reads every uploader.
    cx.defer(tray::retranslate);
    cx.refresh_windows();
}

/// Updates the tray tooltip, e.g. as a pass starts or ends. Deferred until
/// the current update ends: the caller is an `Uploader` being updated, and
/// the tooltip reads every uploader.
fn refresh_tray(cx: &mut App) {
    cx.defer(tray::retranslate);
}

/// Records the organizer's attention after staff acted on it, and recounts
/// the held photos.
pub(crate) fn set_organizer_attention(attention: bool, cx: &mut App) {
    apply_organizer_attention(attention, None, cx);
    refresh_attention(false, cx);
}

fn apply_organizer_attention(
    attention: bool,
    held_photos: Option<Vec<crate::attention_items::HeldItem>>,
    cx: &mut App,
) {
    let shell = cx.global_mut::<Shell>();
    shell.organizer_revision += 1;
    shell.organizer_attention = attention;
    if let Some(held_photos) = held_photos {
        shell.held_photos = held_photos;
    }
    tray::retranslate(cx);
    cx.refresh_windows();
}

/// Every Attention Item waiting, grouped by kind, for the Perlu Perhatian
/// page and its count.
pub(crate) fn attention_items(cx: &App) -> crate::attention_items::Collected {
    let shell = cx.global::<Shell>();
    let archives = UploadKind::ALL.map(|kind| {
        shell.identity_state[kind.index()].archive(&shell.folder_attention[kind.index()])
    });
    crate::attention_items::collect(&archives, &shell.held_photos)
}

/// Records an archive's folders and Unplaced Photos from a folder scan.
pub(crate) fn update_folder_attention(
    kind: UploadKind,
    folders: warehouse_delivery_proof::upload_engine::FolderAttention,
    cx: &mut App,
) {
    let slot = &mut cx.global_mut::<Shell>().folder_attention[kind.index()];
    if *slot != folders {
        *slot = folders;
        cx.refresh_windows();
    }
}

fn refresh_attention(include_identity: bool, cx: &mut App) {
    if cx.global::<Shell>().attention_scan_running {
        return;
    }
    let identity_revision = cx.global::<Shell>().identity_revision;
    let organizer_revision = cx.global::<Shell>().organizer_revision;
    cx.global_mut::<Shell>().attention_scan_running = true;
    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move {
                use warehouse_delivery_proof::{
                    settings::{Settings, database_path, settings_path},
                    upload_ledger::UploadLedger,
                };
                let organizer =
                    (|| -> Result<(bool, Vec<crate::attention_items::HeldItem>), String> {
                        let settings_path = settings_path();
                        let database_path = database_path();
                        let settings = if settings_path.try_exists().map_err(|e| e.to_string())? {
                            Some(Settings::load(&settings_path).map_err(|e| e.to_string())?)
                        } else {
                            None
                        };
                        if settings.is_none()
                            && !database_path.try_exists().map_err(|e| e.to_string())?
                        {
                            return Ok((false, Vec::new()));
                        }
                        let ledger =
                            UploadLedger::open(&database_path).map_err(|e| e.to_string())?;
                        Ok((
                            attention::organizer_attention(settings.as_ref(), &ledger)?,
                            attention::held_items(settings.as_ref(), &ledger)?,
                        ))
                    })();
                let identity = include_identity.then(|| {
                    use warehouse_delivery_proof::upload_engine::{FolderAttention, UploadEngine};
                    let store = warehouse_delivery_proof::credentials::KeyringCredentialStore;
                    // The folder scan rides along with the identity check:
                    // it needs neither Discord nor photo hashing.
                    let mut folders: [Option<FolderAttention>; 2] = Default::default();
                    let mut check = |engine: &UploadEngine, kind: UploadKind| {
                        match engine.scan_folder_attention() {
                            Ok(scan) => folders[kind.index()] = Some(scan),
                            Err(error) => log::warn!("cannot scan folders for attention: {error}"),
                        }
                        engine.scan_identity_attention()
                    };
                    let scans = [
                        attention::identity_attention(&settings_path(), &store, || {
                            warehouse_delivery_proof::settings::upload_engine()
                                .and_then(|engine| check(&engine, UploadKind::Customer))
                                .map(Some)
                        }),
                        attention::identity_attention(&settings_path(), &store, || {
                            match warehouse_delivery_proof::settings::supplier_upload_engine()? {
                                Some(engine) => check(&engine, UploadKind::Supplier).map(Some),
                                None => Ok(None),
                            }
                        }),
                    ];
                    (scans, folders)
                });
                (organizer, identity)
            })
            .await;
        cx.update(|cx| {
            cx.global_mut::<Shell>().attention_scan_running = false;
            if cx.global::<Shell>().organizer_revision == organizer_revision {
                match result.0 {
                    Ok((attention, held_photos)) => {
                        let new = attention && !cx.global::<Shell>().organizer_attention;
                        apply_organizer_attention(attention, Some(held_photos), cx);
                        if new {
                            let message = cx.t("intake-attention-notice");
                            send_attention(message.to_string(), cx);
                        }
                    }
                    Err(error) => {
                        log::warn!("cannot refresh organizer attention: {error}");
                        apply_organizer_attention(true, None, cx);
                    }
                }
            }
            let (scans, folders) = result.1.unzip();
            for (kind, folders) in UploadKind::ALL
                .into_iter()
                .zip(folders.into_iter().flatten())
            {
                if let Some(folders) = folders {
                    update_folder_attention(kind, folders, cx);
                }
            }
            for (kind, identity) in UploadKind::ALL.into_iter().zip(scans.into_iter().flatten()) {
                let index = kind.index();
                if cx.global::<Shell>().identity_revision[index] != identity_revision[index] {
                    continue;
                }
                match identity {
                    Ok(Some(scan)) => update_identity_attention(kind, Ok(scan), cx),
                    Ok(None) => {
                        let shell = cx.global_mut::<Shell>();
                        shell.folder_attention[index] = Default::default();
                        shell.identity_state[index].unconfigured();
                        shell.identity_attention[index] =
                            shell.identity_state[index].needs_attention();
                        tray::retranslate(cx);
                        cx.refresh_windows();
                    }
                    Err(error) => update_identity_attention(kind, Err(error), cx),
                }
            }
        });
    })
    .detach();
}

/// Update the Customer or Supplier identity snapshot from any scan of that
/// archive, preserving failed lookups.
pub(crate) fn update_identity_attention(
    kind: UploadKind,
    result: Result<
        warehouse_delivery_proof::upload_engine::IdentityAttentionScan,
        warehouse_delivery_proof::upload_engine::EngineError,
    >,
    cx: &mut App,
) {
    let index = kind.index();
    if let Err(error) = &result {
        let archive = match kind {
            UploadKind::Customer => "Customer",
            UploadKind::Supplier => "Supplier",
        };
        log::warn!("cannot refresh {archive} identity attention: {error}");
    }
    cx.global_mut::<Shell>().identity_revision[index] += 1;
    let state = &mut cx.global_mut::<Shell>().identity_state[index];
    let new = state.apply(result.map_err(|_| ()));
    let attention = state.needs_attention();
    cx.global_mut::<Shell>().identity_attention[index] = attention;
    tray::retranslate(cx);
    cx.refresh_windows();
    if new {
        let message = cx.t(match kind {
            UploadKind::Customer => "identity-attention-notice",
            UploadKind::Supplier => "supplier-identity-attention-notice",
        });
        send_attention(message.to_string(), cx);
    }
}

/// Requests a desktop notification without blocking the UI thread.
pub(crate) fn notify_attention(message: &str, _window: &mut Window, cx: &mut App) {
    send_attention(message.to_owned(), cx);
}

fn send_attention(message: String, cx: &mut App) {
    if !cx
        .global_mut::<Shell>()
        .notification_gate
        .admit(&message, std::time::Instant::now())
    {
        return;
    }
    let delivered = attention::deliver(&attention::DesktopNotifier(cx), &message);
    if attention::modal_required(
        delivered,
        cx.global::<Shell>().window.is_some(),
        tray::available(cx),
    ) {
        cx.global_mut::<Shell>().pending_modal.push(message);
        show_window(cx);
    }
}

/// Brings the window to the front on `page`, opening it if it is closed.
fn request_page(page: page::Page, cx: &mut App) {
    cx.activate(true);
    cx.global_mut::<Shell>().requested_page = Some(page);
    show_window(cx);
}

/// The problem that stopped uploads, translated, for the window and tray.
fn upload_problem(cx: &App) -> Option<SharedString> {
    let problems = &cx.global::<Shell>().upload_problems;
    let problem = UploadKind::ALL
        .iter()
        .find_map(|kind| problems[kind.index()].as_ref())?;
    Some(cx.message(&Message::from(problem)))
}

/// Brings the existing window to the front, or opens it if there is none.
fn show_window(cx: &mut App) {
    let shell = cx.global::<Shell>();
    if shell.opening {
        return;
    }
    if let Some(handle) = shell.window
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }

    cx.global_mut::<Shell>().opening = true;
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(DISPLAY_NAME.into()),
            ..Default::default()
        }),
        window_bounds: Some(window_state::opening_bounds(cx)),
        app_id: Some(env!("CARGO_PKG_NAME").to_owned()),
        ..Default::default()
    };
    let first_run = crate::setup::needs_setup();
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        let handle = window.window_handle();
        // Follow the system light/dark setting now and whenever it changes.
        gpui_kit::component::Theme::sync_system_appearance(Some(window), cx);
        window
            .observe_window_appearance(|window, cx| {
                gpui_kit::component::Theme::sync_system_appearance(Some(window), cx);
            })
            .detach();
        cx.new(|cx| crate::setup::AppRoot::new(window, cx, first_run, handle))
    });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| {
            let shell = cx.global_mut::<Shell>();
            shell.opening = false;
            match opened {
                Ok((handle, view)) => {
                    shell.window = Some(handle);
                    if let Some(message) = shell.pending_modal.take() {
                        let _ = handle.update(cx, |_, window, cx| {
                            let ok = cx.t("intake-attention-ok");
                            drop(window.prompt(
                                PromptLevel::Warning,
                                &message,
                                None,
                                &[ok.as_ref()],
                                cx,
                            ));
                        });
                    }
                    window_state::track(handle, &view, cx);
                }
                Err(err) => eprintln!("cannot open the window: {err:#}"),
            }
        });
    })
    .detach();
}
