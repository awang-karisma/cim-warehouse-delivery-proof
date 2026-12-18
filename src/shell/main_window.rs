//! The main window: "Upload now", the Deliveries table, language switch and
//! About. Later tickets add their views as further sections in
//! [`MainWindow::render`].

use std::sync::Arc;

use super::{I18n, Shell, Translate};
use crate::build_info::{BUILD_DATE, COMMIT, DISPLAY_NAME, VERSION};
use crate::deliveries::table_view::DeliveriesView;
use crate::i18n::{Language, Message};
use crate::upload_now_view::{MakeEngine, UploadNowView, UploadPassFinished};
use gpui_kit::component::button::Button;
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Selectable, h_flex, v_flex};
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use warehouse_delivery_proof::settings::Settings;

pub struct OpenSettings;

impl EventEmitter<OpenSettings> for MainWindow {}
pub(crate) struct MainWindow {
    upload_now: Entity<UploadNowView>,
    deliveries: Entity<DeliveriesView>,
}

impl MainWindow {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Re-render as soon as the language changes.
        cx.observe_global::<I18n>(|_, cx| cx.notify()).detach();
        cx.observe_global::<Shell>(|_, cx| cx.notify()).detach();
        let make_engine: MakeEngine = Arc::new(warehouse_delivery_proof::settings::upload_engine);
        let upload_now = cx.new(|_| UploadNowView::new(make_engine.clone()));
        let deliveries = cx.new(|cx| DeliveriesView::new(make_engine, window, cx));
        // The table rescans after every pass.
        cx.subscribe(&upload_now, |this, _, event: &UploadPassFinished, cx| {
            this.deliveries.update(cx, |deliveries, cx| {
                deliveries.upload_pass_finished(&event.0, cx)
            });
        })
        .detach();
        Self {
            upload_now,
            deliveries,
        }
    }

    fn deliveries_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        GroupBox::new()
            .title(Label::new(cx.t("deliveries-heading")))
            .child(self.deliveries.clone())
    }

    fn upload_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        GroupBox::new()
            .title(Label::new(cx.t("upload-heading")))
            .child(self.upload_now.clone())
    }

    fn language_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = super::language(cx);
        let buttons = Language::ALL.map(|language| {
            Button::new(SharedString::from(language.code()))
                .label(cx.t(language.name_key()))
                .selected(language == active)
                .outline()
                .on_click(move |_, _, cx| super::set_language(language, cx))
        });
        GroupBox::new()
            .title(Label::new(cx.t("language-heading")))
            .child(h_flex().gap_2().children(buttons))
    }

    fn start_on_boot_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = Settings::load(&warehouse_delivery_proof::settings::settings_path())
            .map(|settings| settings.start_on_boot)
            .unwrap_or(false);
        GroupBox::new()
            .title(Label::new(cx.t("settings-heading")))
            .child(
                Button::new("start-on-boot-toggle")
                    .label(if enabled {
                        cx.t("settings-start-enabled")
                    } else {
                        cx.t("settings-start-disabled")
                    })
                    .outline()
                    .on_click(cx.listener(|_, _, _, _| {
                        if let Err(error) = toggle_start_on_boot() {
                            log::error!("could not change start-on-boot: {error}");
                        }
                    })),
            )
            .child(
                Button::new("edit-settings")
                    .label(cx.t("settings-edit"))
                    .outline()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettings))),
            )
    }

    fn about_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let build_date: SharedString = if BUILD_DATE.is_empty() {
            cx.t("about-build-date-unknown")
        } else {
            BUILD_DATE.into()
        };
        GroupBox::new()
            .title(Label::new(cx.t("about-heading")))
            .child(
                DescriptionList::horizontal()
                    .columns(1)
                    .bordered(false)
                    .label_width(px(140.))
                    .item(cx.t("about-version"), VERSION, 1)
                    .item(cx.t("about-commit"), COMMIT, 1)
                    .item(cx.t("about-build-date"), build_date, 1),
            )
    }
}

fn toggle_start_on_boot() -> Result<(), String> {
    let path = warehouse_delivery_proof::settings::settings_path();
    let mut settings = Settings::load(&path).map_err(|error| error.to_string())?;
    settings.start_on_boot = !settings.start_on_boot;
    crate::start_on_boot::system()?.set_enabled(settings.start_on_boot)?;
    let bytes = serde_json::to_vec_pretty(&serde_json::json!({
        "proof_folder": settings.proof_folder,
        "server_id": settings.server_id,
        "category_id": settings.category_id,
        "proof_forum_id": settings.proof_forum_id,
        "time_zone": settings.time_zone,
        "start_on_boot": settings.start_on_boot,
    }))
    .map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = cx.global::<Shell>().last_error.clone();
        let upload_problem = super::upload_problem(cx).map(|problem| {
            cx.message(&Message::new("upload-stopped").arg("problem", problem.as_ref()))
        });
        let hint = cx.message(&Message::new("window-close-hint").arg("app", DISPLAY_NAME));
        v_flex()
            .id("main-window")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().text_xl().child(DISPLAY_NAME))
            .child(Label::new(hint).text_color(cx.theme().muted_foreground))
            .children(error.map(|e| Label::new(cx.message(&e)).text_color(cx.theme().danger)))
            .children(upload_problem.map(|p| Label::new(p).text_color(cx.theme().danger)))
            .child(self.upload_section(cx))
            .child(self.deliveries_section(cx))
            .child(self.language_section(cx))
            .child(self.start_on_boot_section(cx))
            .child(self.about_section(cx))
    }
}
