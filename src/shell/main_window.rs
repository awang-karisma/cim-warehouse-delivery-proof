//! The warehouse workbench: a sidebar with Perlu Perhatian, Foto Masuk,
//! Pengiriman and Penerimaan Barang, and Pengaturan at its foot.

use std::sync::Arc;

use super::page::{
    self, Page, ShowAttention, ShowDeliveries, ShowPhotoIntake, ShowSupplierReceipts,
};
use super::{I18n, Shell, Translate};
use crate::build_info::{BUILD_DATE, COMMIT, DISPLAY_NAME, VERSION};
use crate::deliveries::table_view::{DeliveriesView, OpenSettingsPage};
use crate::i18n::{Language, Message};
use crate::photo_organizer_view::PhotoOrganizerView;
use crate::supplier_view::SupplierView;
use crate::upload_now_view::{MakeEngine, UploadNowView, UploadPassFinished};
use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::Button;
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::{ScrollableElement, ScrollbarAxis};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme, Icon, IconName, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::{
    Action, AnyElement, AppContext, Context, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use warehouse_delivery_proof::settings::Settings;

pub struct OpenSettings;

impl EventEmitter<OpenSettings> for MainWindow {}

/// The main window: a sidebar of pages beside the content area.
///
/// The content column holds, top to bottom, the banners
/// ([`MainWindow::banners`]) and the current page. The window's last row,
/// under both the sidebar and the content, is free for a status bar.
pub(crate) struct MainWindow {
    page: Page,
    page_scroll: [ScrollHandle; Page::ALL.len()],
    /// Keeps keyboard focus inside the window so Ctrl+1–4 reach it.
    focus: FocusHandle,
    /// The page just changed: put the focus where its keys work.
    focus_page: bool,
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
        // "Buka Pengaturan" in an empty state opens Pengaturan.
        cx.subscribe(&deliveries, |this, _, _: &OpenSettingsPage, cx| {
            this.show(Page::Settings, cx)
        })
        .detach();
        cx.subscribe(&supplier, |this, _, _: &OpenSettingsPage, cx| {
            this.show(Page::Settings, cx)
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            page: Page::START,
            page_scroll: Page::ALL.map(|_| ScrollHandle::new()),
            focus,
            focus_page: false,
            upload_now,
            deliveries,
            supplier,
            photo_organizer: cx.new(|_| PhotoOrganizerView::new()),
        }
    }

    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            // The archive pages take the focus when they show, so Ctrl+F and
            // F5 work at once (done in render, which has the window).
            self.focus_page = true;
            cx.notify();
        }
    }

    fn show_action(&mut self, action: &dyn Action, cx: &mut Context<Self>) {
        if let Some(page) = Page::for_action(action) {
            self.show(page, cx);
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let attention = super::attention_summary(cx).total();
        let items = Page::SIDEBAR.map(|page| {
            let item = SidebarMenuItem::new(cx.t(page.key()))
                .id(page.key())
                .icon(Icon::new(icon(page)))
                .active(self.page == page)
                .on_click(cx.listener(move |this, _, _, cx| this.show(page, cx)));
            // Only Perlu Perhatian shows a count.
            if page == Page::Attention {
                item.suffix(move |_, _| Badge::new().count(attention).child(div().size_4()))
            } else {
                item
            }
        });
        let settings = Page::Settings;
        Sidebar::new("sidebar")
            .collapsible(SidebarCollapsible::None)
            .w(px(220.))
            .header(
                SidebarHeader::new().child(
                    Label::new(DISPLAY_NAME)
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD),
                ),
            )
            .child(SidebarMenu::new().children(items))
            .footer(
                SidebarFooter::new()
                    .selected(self.page == settings)
                    .justify_start()
                    .cursor_pointer()
                    .child(Icon::new(icon(settings)))
                    .child(Label::new(cx.t(settings.key())))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.show(settings, cx)),
                    ),
            )
    }

    /// Messages above every page: the last error and why uploads stopped.
    fn banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let error = cx.global::<Shell>().last_error.clone();
        let upload_problem = super::upload_problem(cx).map(|problem| {
            cx.message(&Message::new("upload-stopped").arg("problem", problem.as_ref()))
        });
        [error.map(|e| cx.message(&e)), upload_problem]
            .into_iter()
            .flatten()
            .map(|text| {
                div()
                    .px_6()
                    .pt_4()
                    .child(Label::new(text).text_color(cx.theme().danger))
                    .into_any_element()
            })
            .collect()
    }

    /// Until the full Perlu Perhatian page: what is waiting, by kind, with a
    /// button to the page where staff resolve it today.
    fn attention_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = super::attention_summary(cx);
        if summary.total() == 0 {
            return v_flex().child(Label::new(cx.t("attention-none")));
        }
        let archives = [
            (super::UploadKind::Customer, Page::Deliveries),
            (super::UploadKind::Supplier, Page::SupplierReceipts),
        ];
        let mut rows: Vec<(Message, Page)> = Vec::new();
        for (kind, page) in archives {
            let index = kind.index();
            let archive = cx.t(page.key());
            let mut add = |message: Message, count: usize| {
                if count > 0 {
                    rows.push((message.arg("archive", archive.as_ref()), page));
                }
            };
            add(
                Message::new("attention-identity").arg("count", summary.identity_problems[index]),
                summary.identity_problems[index],
            );
            add(
                Message::new("attention-similar").arg("count", summary.similar_names[index]),
                summary.similar_names[index],
            );
            add(
                Message::new("attention-check-failed"),
                usize::from(summary.check_failed[index]),
            );
        }
        if summary.held_photos > 0 {
            rows.push((
                Message::new("attention-held").arg("count", summary.held_photos),
                Page::PhotoIntake,
            ));
        }
        v_flex()
            .gap_3()
            .child(Label::new(cx.t("attention-intro")))
            .children(rows.into_iter().enumerate().map(|(row, (message, page))| {
                let open = cx.message(
                    &Message::new("attention-open").arg("page", cx.t(page.key()).as_ref()),
                );
                h_flex()
                    .gap_3()
                    .flex_wrap()
                    .child(Label::new(cx.message(&message)))
                    .child(
                        Button::new(("attention-open", row))
                            .label(open)
                            .small()
                            .outline()
                            .on_click(cx.listener(move |this, _, _, cx| this.show(page, cx))),
                    )
            }))
    }

    fn deliveries_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        crate::archive_layout::archive_page(
            Some(self.upload_section(cx).into_any_element()),
            &self.deliveries,
            cx,
        )
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(self.start_on_boot_section(cx))
            .child(self.language_section(cx))
            .child(self.about_section(cx))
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
        if std::mem::take(&mut self.focus_page) {
            match self.page {
                Page::Deliveries => {
                    let deliveries = self.deliveries.clone();
                    deliveries.update(cx, |view, cx| view.focus_page(window, cx));
                }
                Page::SupplierReceipts => {
                    let supplier = self.supplier.clone();
                    supplier.update(cx, |view, cx| view.focus_page(window, cx));
                }
                _ => {}
            }
        }
        let page = match self.page {
            Page::Attention => self.attention_page(cx).into_any_element(),
            Page::PhotoIntake => self.photo_organizer.clone().into_any_element(),
            Page::Deliveries => self.deliveries_page(cx).into_any_element(),
            Page::SupplierReceipts => self.supplier.clone().into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
        };
        let scroll = &self.page_scroll[self.page.index()];
        let body = if matches!(self.page, Page::Deliveries | Page::SupplierReceipts) {
            // The archive pages have a definite height and lay themselves out:
            // the table fills it, and the detail scrolls by itself.
            div()
                .id(self.page.key())
                .w_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(page)
                .into_any_element()
        } else {
            div()
                .id(self.page.key())
                .w_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_x_scroll()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(v_flex().w_full().gap_4().p_6().child(page))
                .scrollbar(scroll, ScrollbarAxis::Both)
                .into_any_element()
        };
        let content = v_flex()
            .id("content")
            .flex_1()
            .min_w_0()
            .h_full()
            .children(self.banners(cx))
            .child(body);
        v_flex()
            .id("main-window")
            .key_context(page::KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(
                cx.listener(|this, action: &ShowAttention, _, cx| this.show_action(action, cx)),
            )
            .on_action(
                cx.listener(|this, action: &ShowPhotoIntake, _, cx| this.show_action(action, cx)),
            )
            .on_action(
                cx.listener(|this, action: &ShowDeliveries, _, cx| this.show_action(action, cx)),
            )
            .on_action(cx.listener(|this, action: &ShowSupplierReceipts, _, cx| {
                this.show_action(action, cx)
            }))
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(content),
            )
        // A status bar goes here, as the window's last row.
    }
}

fn icon(page: Page) -> IconName {
    match page {
        Page::Attention => IconName::TriangleAlert,
        Page::PhotoIntake => IconName::Inbox,
        Page::Deliveries => IconName::FolderOpen,
        Page::SupplierReceipts => IconName::Building2,
        Page::Settings => IconName::Settings,
    }
}
