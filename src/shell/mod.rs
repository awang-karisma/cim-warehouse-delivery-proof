//! The GPUI Kit shell: tray icon, main window and app lifetime.
//!
//! The tray owns the app's lifetime: closing the window only hides the app to
//! the tray, and "Quit" in the tray menu is the only way to exit
//! (`QuitMode::Explicit`). Patterns from
//! `.scratch/delivery-proof/prototype-tray-heic-findings.md`.

pub(crate) mod main_window;
mod tray;

use std::path::PathBuf;

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Global, PromptLevel, QuitMode, SharedString,
    TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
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
            gpui_kit::init(cx);
            gpui_kit::component::set_locale(language.code());
            cx.set_quit_mode(QuitMode::Explicit); // closing the window no longer quits
            cx.set_global(I18n(Translator::new(language)));
            cx.set_global(Shell {
                window: None,
                opening: false,
                preferences_path,
                last_error: None,
                upload_problem: None,
                organizer_attention: false,
                identity_attention: false,
            });
            cx.on_window_closed(|cx, closed| {
                let shell = cx.global_mut::<Shell>();
                if shell.window.is_some_and(|w| w.window_id() == closed) {
                    shell.window = None;
                }
            })
            .detach();

            tray::start(cx);
            refresh_organizer_attention(cx);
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
    window: Option<AnyWindowHandle>,
    /// A window is being opened; ignore further "show" requests until it is.
    opening: bool,
    preferences_path: Option<PathBuf>,
    /// The last error to show in the window, e.g. the language choice not saving.
    last_error: Option<Message>,
    /// Why uploads stopped, when staff must fix it (a rejected token, a
    /// missing permission, a deleted Proof Forum…). Shown in the window and
    /// the tray tooltip until a pass succeeds.
    upload_problem: Option<Notice>,
    organizer_attention: bool,
    identity_attention: bool,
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

/// Records why uploads stopped (`None` once a pass succeeds) and updates the
/// window and tray tooltip.
pub fn set_upload_problem(problem: Option<Notice>, cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    if shell.upload_problem == problem {
        return;
    }
    shell.upload_problem = problem;
    tray::retranslate(cx);
    cx.refresh_windows();
}

pub(crate) fn set_organizer_attention(attention: bool, cx: &mut App) {
    cx.global_mut::<Shell>().organizer_attention = attention;
    tray::retranslate(cx);
    cx.refresh_windows();
}

fn refresh_organizer_attention(cx: &mut App) {
    use warehouse_delivery_proof::{
        photo_organizer::{OrganizationSession, held_photos},
        settings::{Settings, database_path, settings_path},
        upload_ledger::UploadLedger,
    };
    let pending = UploadLedger::open(&database_path())
        .ok()
        .is_some_and(|ledger| {
            held_photos(&ledger).is_ok_and(|held| !held.is_empty())
                || Settings::load(&settings_path())
                    .ok()
                    .and_then(|settings| {
                        OrganizationSession::load_draft(&settings, &ledger)
                            .ok()
                            .flatten()
                    })
                    .is_some_and(|draft| !draft.failures.is_empty())
        });
    set_organizer_attention(pending, cx);
}

/// Keeps Customer identity attention visible while the window is hidden.
pub fn set_identity_attention(attention: bool, cx: &mut App) {
    if cx.global::<Shell>().identity_attention != attention {
        cx.global_mut::<Shell>().identity_attention = attention;
        tray::retranslate(cx);
    }
}

/// Deliver an OS notification, falling back to a modal if delivery fails.
pub(crate) fn notify_attention(message: &str, window: &mut Window, cx: &mut App) {
    if let Err(error) = notify_rust::Notification::new()
        .summary(DISPLAY_NAME)
        .body(message)
        .show()
    {
        log::warn!("cannot send desktop notification: {error}");
        // The tray tooltip is persistent status, not a notification channel.
        let ok = cx.t("intake-attention-ok");
        drop(window.prompt(PromptLevel::Warning, message, None, &[ok.as_ref()], cx));
    }
}

/// The problem that stopped uploads, translated, for the window and tray.
fn upload_problem(cx: &App) -> Option<SharedString> {
    let problem = cx.global::<Shell>().upload_problem.as_ref()?;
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
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(900.), px(720.)),
            cx,
        ))),
        app_id: Some(env!("CARGO_PKG_NAME").to_owned()),
        ..Default::default()
    };
    let first_run = crate::setup::needs_setup();
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        let handle = window.window_handle();
        cx.new(|cx| crate::setup::AppRoot::new(window, cx, first_run, handle))
    });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| {
            let shell = cx.global_mut::<Shell>();
            shell.opening = false;
            match opened {
                Ok((handle, _view)) => shell.window = Some(handle),
                Err(err) => eprintln!("cannot open the window: {err:#}"),
            }
        });
    })
    .detach();
}
