//! The warehouse workbench: Deliveries, Supplier Receipts, Photo Intake, and Settings.

use std::sync::Arc;

use super::{I18n, Shell, Translate};
use crate::build_info::{BUILD_DATE, COMMIT, DISPLAY_NAME, VERSION};
use crate::deliveries::table_view::{DeliveriesView, OpenSettingsPage};
use crate::i18n::{Language, Message};
use crate::photo_organizer_view::PhotoOrganizerView;
use crate::supplier_view::SupplierView;
use crate::upload_now_view::{MakeEngine, UploadNowView, UploadPassFinished};
use gpui_kit::component::button::Button;
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::{ScrollableElement, ScrollbarAxis};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme, Selectable, h_flex, v_flex};
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement,
    Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use warehouse_delivery_proof::settings::Settings;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Workspace {
    Deliveries,
    SupplierReceipts,
    PhotoIntake,
    Settings,
}

impl Workspace {
    const ALL: [Self; 4] = [
        Self::Deliveries,
        Self::SupplierReceipts,
        Self::PhotoIntake,
        Self::Settings,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Deliveries => "workspace-deliveries",
            Self::SupplierReceipts => "workspace-supplier-receipts",
            Self::PhotoIntake => "workspace-photo-intake",
            Self::Settings => "workspace-settings",
        }
    }
}

pub struct OpenSettings;

impl EventEmitter<OpenSettings> for MainWindow {}
pub(crate) struct MainWindow {
    workspace: Workspace,
    workspace_scroll: [ScrollHandle; Workspace::ALL.len()],
    upload_now: Entity<UploadNowView>,
    deliveries: Entity<DeliveriesView>,
    supplier: Entity<SupplierView>,
    photo_organizer: Entity<PhotoOrganizerView>,
}

impl MainWindow {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Re-render as soon as the language changes.
        cx.observe_global::<I18n>(|_, cx| cx.notify()).detach();
        cx.observe_global::<Shell>(|_, cx| cx.notify()).detach();
        let make_engine: MakeEngine = Arc::new(warehouse_delivery_proof::settings::upload_engine);
        let upload_now = cx.new(|cx| UploadNowView::new(super::UploadKind::Customer, cx));
        let deliveries = cx.new(|cx| DeliveriesView::new(make_engine, window, cx));
        // The table rescans after every pass.
        cx.subscribe(&upload_now, |this, _, event: &UploadPassFinished, cx| {
            this.deliveries.update(cx, |deliveries, cx| {
                deliveries.upload_pass_finished(&event.0, cx)
            });
        })
        .detach();
        let supplier = cx.new(|cx| SupplierView::new(window, cx));
        // "Buka Pengaturan" in an empty state switches to the Settings tab.
        cx.subscribe(&deliveries, |this, _, _: &OpenSettingsPage, cx| {
            this.show_settings(cx)
        })
        .detach();
        cx.subscribe(&supplier, |this, _, _: &OpenSettingsPage, cx| {
            this.show_settings(cx)
        })
        .detach();
        Self {
            workspace: Workspace::Deliveries,
            workspace_scroll: Workspace::ALL.map(|_| ScrollHandle::new()),
            upload_now,
            deliveries,
            supplier,
            photo_organizer: cx.new(|_| PhotoOrganizerView::new()),
        }
    }

    fn show_settings(&mut self, cx: &mut Context<Self>) {
        self.workspace = Workspace::Settings;
        cx.notify();
    }

    fn navigation(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("workspace-navigation")
            .underline()
            .menu(window.viewport_size().width < px(320.))
            .selected_index(self.workspace as usize)
            .w_full()
            .flex_shrink_0()
            .px_2()
            .children(Workspace::ALL.map(|workspace| {
                Tab::new()
                    .label(cx.t(workspace.key()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.workspace != workspace {
                            this.workspace = workspace;
                            cx.notify();
                        }
                    }))
            }))
    }

    fn deliveries_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(self.upload_section(cx))
            .child(self.deliveries_section(cx))
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(self.start_on_boot_section(cx))
            .child(self.language_section(cx))
            .child(self.about_section(cx))
    }

    fn deliveries_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        GroupBox::new()
            .title(Label::new(cx.t("deliveries-heading")))
            .child(self.deliveries.clone())
    }

    fn upload_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        GroupBox::new()
            .pb_4()
            .border_b_1()
            .border_color(cx.theme().border)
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
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .title(Label::new(cx.t("language-heading")))
            .child(h_flex().flex_wrap().gap_2().children(buttons))
    }

    fn start_on_boot_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = Settings::load(&warehouse_delivery_proof::settings::settings_path())
            .map(|settings| settings.start_on_boot)
            .unwrap_or(false);
        GroupBox::new()
            .title(Label::new(cx.t("settings-heading")))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("edit-settings")
                            .label(cx.t("settings-edit"))
                            .outline()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettings))),
                    )
                    .child(
                        Button::new("start-on-boot-toggle")
                            .label(if enabled {
                                cx.t("settings-start-enabled")
                            } else {
                                cx.t("settings-start-disabled")
                            })
                            .outline()
                            .on_click(cx.listener(|_, _, _, cx| {
                                if let Err(error) = toggle_start_on_boot() {
                                    log::error!("could not change start-on-boot: {error}");
                                }
                                cx.notify();
                            })),
                    ),
            )
    }

    fn about_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let build_date: SharedString = if BUILD_DATE.is_empty() {
            cx.t("about-build-date-unknown")
        } else {
            BUILD_DATE.into()
        };
        GroupBox::new()
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .title(Label::new(cx.t("about-heading")))
            .child(
                DescriptionList::vertical()
                    .columns(1)
                    .bordered(false)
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
    settings.save(&path)
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = cx.global::<Shell>().last_error.clone();
        let upload_problem = super::upload_problem(cx).map(|problem| {
            cx.message(&Message::new("upload-stopped").arg("problem", problem.as_ref()))
        });
        let hint = cx.message(&Message::new("window-close-hint").arg("app", DISPLAY_NAME));
        let page = match self.workspace {
            Workspace::Deliveries => self.deliveries_page(cx).into_any_element(),
            Workspace::SupplierReceipts => self.supplier.clone().into_any_element(),
            Workspace::PhotoIntake => self.photo_organizer.clone().into_any_element(),
            Workspace::Settings => self.settings_page(cx).into_any_element(),
        };
        let scroll = &self.workspace_scroll[self.workspace as usize];
        // The viewport scrolls its direct child; give the existing filter row room.
        let min_width = if matches!(
            self.workspace,
            Workspace::Deliveries | Workspace::SupplierReceipts
        ) {
            px(480.)
        } else {
            px(0.)
        };
        v_flex()
            .id("main-window")
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.navigation(window, cx))
            .child(
                div()
                    .id(self.workspace.key())
                    .w_full()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_x_scroll()
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .child(
                        v_flex()
                            .w_full()
                            .min_w(min_width)
                            .gap_4()
                            .p_4()
                            .children(
                                error.map(|e| {
                                    Label::new(cx.message(&e)).text_color(cx.theme().danger)
                                }),
                            )
                            .children(
                                upload_problem.map(|p| Label::new(p).text_color(cx.theme().danger)),
                            )
                            .child(page),
                    )
                    .scrollbar(scroll, ScrollbarAxis::Both),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .px_4()
                    .py_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(hint),
            )
    }
}
