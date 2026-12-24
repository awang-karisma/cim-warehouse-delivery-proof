//! The "Upload now" section of the main window: one button and a result line.
//! Text comes from the shell's translation system; the core's results and
//! errors arrive as [`Notice`] message keys.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::*;
use warehouse_delivery_proof::notice::{Notice, keys};
use warehouse_delivery_proof::upload_engine::{EngineError, UploadEngine, UploadPassReport};

use crate::i18n::Message;
use crate::shell::Translate;

/// Builds the engine for one pass (re-reading the settings each time).
pub type MakeEngine = Arc<dyn Fn() -> Result<UploadEngine, EngineError> + Send + Sync>;

/// Emitted when an upload pass ends, with its result.
pub struct UploadPassFinished(pub Result<UploadPassReport, EngineError>);

pub struct UploadNowView {
    make_engine: MakeEngine,
    running: bool,
    result: Option<Notice>,
    /// Per-photo problems of the last pass, shown under the result line.
    photo_errors: Vec<Notice>,
    supplier: bool,
}

impl EventEmitter<UploadPassFinished> for UploadNowView {}

impl UploadNowView {
    pub fn new(make_engine: MakeEngine) -> Self {
        Self::with_kind(make_engine, false)
    }

    pub fn new_supplier(make_engine: MakeEngine) -> Self {
        Self::with_kind(make_engine, true)
    }

    fn with_kind(make_engine: MakeEngine, supplier: bool) -> Self {
        Self {
            make_engine,
            running: false,
            result: None,
            photo_errors: Vec::new(),
            supplier,
        }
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
            let result = pass.await;
            this.update(cx, |view, cx| {
                view.running = false;
                view.result = match &result {
                    Ok(report) => Some(report.notice()),
                    // The window shows it at the top until a pass succeeds.
                    Err(error) if error.needs_staff() => None,
                    Err(error) => Some(error.notice().clone()),
                };
                view.photo_errors = match &result {
                    Ok(report) => report.photo_errors.clone(),
                    Err(_) => Vec::new(),
                };
                match &result {
                    Ok(_) => crate::shell::set_upload_problem(None, cx),
                    Err(error) if error.needs_staff() => {
                        crate::shell::set_upload_problem(Some(error.notice().clone()), cx)
                    }
                    Err(_) => {}
                }
                cx.emit(UploadPassFinished(result));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UploadNowView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result_line = if self.running {
            Some(cx.t(if self.supplier {
                "supplier-upload-running"
            } else {
                "upload-now-running"
            }))
        } else {
            self.result
                .as_ref()
                .map(|notice| cx.message(&Message::from(notice)))
        };
        let photo_errors = if self.running {
            Vec::new()
        } else {
            self.photo_errors
                .iter()
                .map(|notice| Label::new(cx.message(&Message::from(notice))))
                .collect()
        };
        let button_label = if self.supplier {
            cx.t("supplier-upload-button")
        } else {
            cx.message(&Message::from(&Notice::new(keys::UPLOAD_NOW_BUTTON)))
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                Button::new(if self.supplier {
                    "supplier-upload-now"
                } else {
                    "upload-now"
                })
                .primary()
                .label(button_label)
                .loading(self.running)
                .on_click(cx.listener(|view, _, _, cx| view.upload_now(cx))),
            )
            .children(result_line.map(Label::new))
            .children(photo_errors)
    }
}
