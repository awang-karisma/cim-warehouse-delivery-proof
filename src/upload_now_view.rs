//! The thinnest "Upload now" view: one button and a result line. Ticket 01
//! mounts it in the real window and passes its translation function; until
//! then [`UploadNowView::untranslated`] shows the raw message keys.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::*;
use warehouse_delivery_proof::notice::{Notice, keys};
use warehouse_delivery_proof::upload_engine::{EngineError, UploadEngine};

/// Builds the engine for one pass (re-reading the settings each time).
pub type MakeEngine = Arc<dyn Fn() -> Result<UploadEngine, EngineError> + Send + Sync>;
/// Turns a message key and its arguments into text in the active language.
pub type Translate = Rc<dyn Fn(&Notice) -> SharedString>;

pub struct UploadNowView {
    make_engine: MakeEngine,
    translate: Translate,
    running: bool,
    result: Option<Notice>,
}

impl UploadNowView {
    pub fn new(make_engine: MakeEngine, translate: Translate) -> Self {
        Self {
            make_engine,
            translate,
            running: false,
            result: None,
        }
    }

    /// Shows message keys and arguments as they are, until ticket 01's
    /// translation system provides a [`Translate`].
    pub fn untranslated(make_engine: MakeEngine) -> Self {
        Self::new(make_engine, Rc::new(|notice| notice.to_string().into()))
    }

    fn upload_now(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        cx.notify();
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let pass = cx
                .background_executor()
                .spawn(async move { make_engine().and_then(|engine| engine.upload_pass()) });
            let notice = match pass.await {
                Ok(report) => report.notice(),
                Err(error) => error.notice().clone(),
            };
            this.update(cx, |view, cx| {
                view.running = false;
                view.result = Some(notice);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UploadNowView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.translate;
        let result_line = if self.running {
            Some(t(&Notice::new(keys::UPLOAD_NOW_RUNNING)))
        } else {
            self.result.as_ref().map(|notice| t(notice))
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                Button::new("upload-now")
                    .primary()
                    .label(t(&Notice::new(keys::UPLOAD_NOW_BUTTON)))
                    .loading(self.running)
                    .on_click(cx.listener(|view, _, _, cx| view.upload_now(cx))),
            )
            .children(result_line.map(Label::new))
    }
}

/// Opens a window holding only this view, until ticket 01's window exists.
pub fn run_standalone(title: &'static str) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let make_engine: MakeEngine =
                Arc::new(warehouse_delivery_proof::settings::upload_engine);
            gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|_| UploadNowView::untranslated(make_engine))
            })
            .detach_and_log_err(cx);
        });
}
