//! The "Upload now" section of the main window: one button and a result line,
//! over the archive's [`Uploader`], which also runs the automatic passes.
//! Text comes from the shell's translation system; the core's results and
//! errors arrive as [`Notice`] message keys.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::*;
use warehouse_delivery_proof::notice::{Notice, keys};
use warehouse_delivery_proof::upload_engine::{EngineError, UploadEngine, UploadPassReport};

use crate::deliveries::table_view::format_date;
use crate::i18n::Message;
use crate::shell::{Translate, UploadKind, Uploader};

/// Builds the engine for one pass (re-reading the settings each time).
pub type MakeEngine = Arc<dyn Fn() -> Result<UploadEngine, EngineError> + Send + Sync>;

/// Emitted when an upload pass ends, automatic or not, with its result.
pub struct UploadPassFinished(pub Result<UploadPassReport, EngineError>);

pub struct UploadNowView {
    uploader: Entity<Uploader>,
    result: Option<Notice>,
    /// Per-photo problems of the last pass, shown under the result line.
    photo_errors: Vec<Notice>,
    supplier: bool,
}

impl EventEmitter<UploadPassFinished> for UploadNowView {}

impl UploadNowView {
    pub fn new(kind: UploadKind, cx: &mut Context<Self>) -> Self {
        let uploader = crate::shell::uploader(kind, cx);
        cx.observe(&uploader, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&uploader, |view, _, event: &UploadPassFinished, cx| {
            view.pass_finished(&event.0, cx);
            cx.emit(UploadPassFinished(event.0.clone()));
        })
        .detach();
        Self {
            uploader,
            result: None,
            photo_errors: Vec::new(),
            supplier: kind == UploadKind::Supplier,
        }
    }

    fn pass_finished(
        &mut self,
        result: &Result<UploadPassReport, EngineError>,
        cx: &mut Context<Self>,
    ) {
        self.result = match result {
            Ok(report) => Some(report.notice()),
            // The window shows it at the top until a pass succeeds.
            Err(error) if error.needs_staff() => None,
            Err(error) => Some(error.notice().clone()),
        };
        self.photo_errors = match result {
            Ok(report) => report.photo_errors.clone(),
            Err(_) => Vec::new(),
        };
        cx.notify();
    }

    /// "Uploading 3 of 10 photos: Puskesmas Ubung, 17 December 2026", once
    /// the pass has found what to upload.
    fn progress_line(&self, cx: &App) -> Option<SharedString> {
        let progress = self.uploader.read(cx).progress()?;
        let delivery = progress.delivery.as_ref()?;
        let key = if self.supplier {
            "supplier-upload-progress"
        } else {
            "upload-progress"
        };
        Some(
            cx.message(
                &Message::new(key)
                    .arg("done", progress.done)
                    .arg("total", progress.total)
                    .arg("name", delivery.customer.as_str())
                    .arg("date", format_date(cx, delivery.delivery_date).as_ref()),
            ),
        )
    }
}

impl Render for UploadNowView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.uploader.read(cx).is_running();
        let result_line = if running {
            self.progress_line(cx).or_else(|| {
                Some(cx.t(if self.supplier {
                    "supplier-upload-running"
                } else {
                    "upload-now-running"
                }))
            })
        } else {
            self.result
                .as_ref()
                .map(|notice| cx.message(&Message::from(notice)))
        };
        let photo_errors = if running {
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
                .loading(running)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.uploader
                        .update(cx, |uploader, cx| uploader.upload_now(cx))
                })),
            )
            .children(result_line.map(Label::new))
            .children(photo_errors)
    }
}
