//! The "Discord copies and disk space" section of the Delivery detail view
//! (and the Supplier Receipt detail view, through the supplier engine): a
//! Verify button and a Free space button that first states how many photos
//! and how much space it would free, and asks to confirm. The engine does the
//! checking and deleting; this section only shows its results.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::{
    DeliveryKey, FreeSpacePreview, FreeSpaceReport, KeptReason, VerifyReport,
};

use crate::i18n::{Language, Message};
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

/// Emitted when Verify or Free space changed what is on disk or Pending.
pub struct FreeSpaceFinished;

enum State {
    Idle,
    Previewing,
    Confirming(FreeSpacePreview),
    Verifying,
    Freeing,
}

enum Outcome {
    Verified(VerifyReport),
    Freed(FreeSpaceReport),
    Nothing,
    Failed(Notice),
}

pub struct FreeSpaceView {
    key: DeliveryKey,
    make_engine: MakeEngine,
    state: State,
    outcome: Option<Outcome>,
    /// The Delivery left the folder (after freeing it, usually): no more actions.
    gone: bool,
}

impl EventEmitter<FreeSpaceFinished> for FreeSpaceView {}

impl FreeSpaceView {
    pub fn new(key: DeliveryKey, make_engine: MakeEngine) -> Self {
        Self {
            key,
            make_engine,
            state: State::Idle,
            outcome: None,
            gone: false,
        }
    }

    pub fn set_gone(&mut self, gone: bool, cx: &mut Context<Self>) {
        if self.gone != gone {
            self.gone = gone;
            cx.notify();
        }
    }

    fn busy(&self) -> bool {
        !matches!(self.state, State::Idle | State::Confirming(_))
    }

    fn verify(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.state = State::Verifying;
        self.outcome = None;
        cx.notify();
        let (make_engine, key) = (self.make_engine.clone(), self.key.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { make_engine().and_then(|engine| engine.verify(&key)) })
                .await;
            this.update(cx, |view, cx| {
                view.state = State::Idle;
                view.outcome = Some(match result {
                    Ok(report) => Outcome::Verified(report),
                    Err(error) => Outcome::Failed(error.notice().clone()),
                });
                cx.emit(FreeSpaceFinished);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Asks the engine what freeing would delete, then asks staff to confirm.
    fn preview(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.state = State::Previewing;
        self.outcome = None;
        cx.notify();
        let (make_engine, key) = (self.make_engine.clone(), self.key.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(
                    async move { make_engine().and_then(|engine| engine.free_space_preview(&key)) },
                )
                .await;
            this.update(cx, |view, cx| {
                match result {
                    Ok(preview) if preview.photos > 0 => view.state = State::Confirming(preview),
                    Ok(_) => {
                        view.state = State::Idle;
                        view.outcome = Some(Outcome::Nothing);
                    }
                    Err(error) => {
                        view.state = State::Idle;
                        view.outcome = Some(Outcome::Failed(error.notice().clone()));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn free_space(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.state, State::Confirming(_)) {
            return;
        }
        self.state = State::Freeing;
        cx.notify();
        let (make_engine, key) = (self.make_engine.clone(), self.key.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { make_engine().and_then(|engine| engine.free_space(&key)) })
                .await;
            this.update(cx, |view, cx| {
                view.state = State::Idle;
                view.outcome = Some(match result {
                    Ok(report) => Outcome::Freed(report),
                    Err(error) => Outcome::Failed(error.notice().clone()),
                });
                cx.emit(FreeSpaceFinished);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, State::Confirming(_)) {
            self.state = State::Idle;
            cx.notify();
        }
    }

    fn outcome_lines(&self, cx: &App) -> Vec<(SharedString, bool)> {
        let language = crate::shell::language(cx);
        match &self.outcome {
            None => Vec::new(),
            Some(Outcome::Nothing) => vec![(cx.t("free-space-nothing"), false)],
            Some(Outcome::Failed(notice)) => vec![(cx.message(&Message::from(notice)), true)],
            Some(Outcome::Verified(report)) => vec![(
                cx.message(
                    &Message::new("free-space-verify-result")
                        .arg("verified", report.verified)
                        .arg("missing", report.missing),
                ),
                report.missing > 0,
            )],
            Some(Outcome::Freed(report)) => {
                let mut lines = vec![(
                    cx.message(
                        &Message::new("free-space-result")
                            .arg("photos", report.deleted_photos)
                            .arg("size", size_text(cx, report.freed_bytes, language)),
                    ),
                    false,
                )];
                lines.push((
                    cx.t(if report.delivery_folder_removed {
                        "free-space-folder-removed"
                    } else {
                        "free-space-folder-kept"
                    }),
                    false,
                ));
                for kept in &report.kept {
                    let file = kept
                        .path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| kept.path.display().to_string());
                    lines.push((
                        cx.message(&Message::new(kept_key(kept.reason)).arg("file", file)),
                        kept.reason == KeptReason::MissingInDiscord,
                    ));
                }
                lines
            }
        }
    }
}

fn kept_key(reason: KeptReason) -> &'static str {
    match reason {
        KeptReason::Pending => "free-space-kept-pending",
        KeptReason::MissingInDiscord => "free-space-kept-missing",
        KeptReason::Unverifiable => "free-space-kept-unverifiable",
        KeptReason::Changed => "free-space-kept-changed",
        KeptReason::NotDeleted => "free-space-kept-not-deleted",
    }
}

fn size_text(cx: &App, bytes: u64, language: Language) -> String {
    let (key, amount) = size_amount(bytes, language);
    cx.message(&Message::new(key).arg("amount", amount))
        .to_string()
}

/// A size in KB (whole, rounded up) below 1 MB, otherwise in MB with one
/// decimal, written with the language's decimal separator.
fn size_amount(bytes: u64, language: Language) -> (&'static str, String) {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    if bytes < MB {
        return ("free-space-size-kb", bytes.div_ceil(KB).to_string());
    }
    let tenths = (bytes * 10).div_ceil(MB);
    let text = format!("{}.{}", tenths / 10, tenths % 10);
    let text = match language {
        Language::Indonesian => text.replace('.', ","),
        Language::English => text,
    };
    ("free-space-size-mb", text)
}

impl Render for FreeSpaceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = crate::shell::language(cx);
        let mut section = v_flex().gap_2().child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(cx.t("free-space-heading")),
        );
        match &self.state {
            State::Verifying => {
                section = section.child(Label::new(cx.t("free-space-verify-running")));
            }
            State::Freeing => {
                section = section.child(Label::new(cx.t("free-space-running")));
            }
            State::Confirming(preview) => {
                let preview = *preview;
                section = section
                    .child(Label::new(
                        cx.message(
                            &Message::new("free-space-confirm")
                                .arg("photos", preview.photos)
                                .arg("size", size_text(cx, preview.bytes, language)),
                        ),
                    ))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("free-space-confirm")
                                    .danger()
                                    .small()
                                    .label(
                                        cx.message(
                                            &Message::new("free-space-confirm-button")
                                                .arg("photos", preview.photos),
                                        ),
                                    )
                                    .on_click(cx.listener(|view, _, _, cx| view.free_space(cx))),
                            )
                            .child(
                                Button::new("free-space-cancel")
                                    .ghost()
                                    .small()
                                    .label(cx.t("free-space-cancel"))
                                    .on_click(cx.listener(|view, _, _, cx| view.cancel(cx))),
                            ),
                    );
            }
            State::Idle | State::Previewing if !self.gone => {
                let previewing = matches!(self.state, State::Previewing);
                section = section.child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("free-space-verify")
                                .small()
                                .label(cx.t("free-space-verify-button"))
                                .disabled(previewing)
                                .on_click(cx.listener(|view, _, _, cx| view.verify(cx))),
                        )
                        .child(
                            Button::new("free-space-open")
                                .small()
                                .label(cx.t("free-space-button"))
                                .loading(previewing)
                                .on_click(cx.listener(|view, _, _, cx| view.preview(cx))),
                        ),
                );
            }
            State::Idle | State::Previewing => {}
        }
        let danger = cx.theme().danger;
        for (line, warn) in self.outcome_lines(cx) {
            let label = Label::new(line);
            section = section.child(if warn {
                label.text_color(danger)
            } else {
                label
            });
        }
        section
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's glob export has its own `test` attribute.
    use super::{KeptReason, Language, kept_key, size_amount};

    #[test]
    fn sizes_are_kilobytes_below_a_megabyte_then_megabytes_with_one_decimal() {
        assert_eq!(
            size_amount(1, Language::English),
            ("free-space-size-kb", "1".into())
        );
        assert_eq!(
            size_amount(2048, Language::English),
            ("free-space-size-kb", "2".into())
        );
        assert_eq!(
            size_amount(3 * 1024 * 1024 / 2, Language::English),
            ("free-space-size-mb", "1.5".into())
        );
        assert_eq!(
            size_amount(3 * 1024 * 1024 / 2, Language::Indonesian),
            ("free-space-size-mb", "1,5".into())
        );
        assert_eq!(
            size_amount(10 * 1024 * 1024, Language::English),
            ("free-space-size-mb", "10.0".into())
        );
    }

    #[test]
    fn every_kept_reason_has_text_in_both_languages() {
        use crate::i18n::Translator;
        for language in Language::ALL {
            let t = Translator::new(language);
            for reason in [
                KeptReason::Pending,
                KeptReason::MissingInDiscord,
                KeptReason::Unverifiable,
                KeptReason::Changed,
                KeptReason::NotDeleted,
            ] {
                assert_ne!(
                    t.t(kept_key(reason)),
                    kept_key(reason),
                    "{}",
                    language.code()
                );
            }
        }
    }
}
