//! The warehouse workbench: a sidebar with Perlu Perhatian, Foto Masuk,
//! Pengiriman and Penerimaan Barang, and Pengaturan at its foot.

use std::sync::Arc;

use super::page::{
    self, Page, ShowAttention, ShowDeliveries, ShowPhotoIntake, ShowSupplierReceipts,
};
use super::status_bar::{self, Banner, Segment, UploadAll, UploadCustomer, UploadSupplier};
use super::{I18n, Shell, Translate, UploadKind, uploader};
use crate::build_info::{BUILD_DATE, COMMIT, DISPLAY_NAME, VERSION};
use crate::deliveries::table_view::{DeliveriesView, OpenSettingsPage, format_date};
use crate::i18n::{Language, Message};
use crate::photo_organizer_view::PhotoOrganizerView;
use crate::supplier_view::SupplierView;
use crate::upload_now_view::{MakeEngine, UploadPassFinished};
use gpui_kit::component::alert::Alert;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::{Button, ButtonVariants, DropdownButton};
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::{ScrollableElement, ScrollbarAxis};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Action, AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, FontWeight,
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
        let deliveries = cx.new(|cx| DeliveriesView::new(make_engine, window, cx));
        // The table rescans after every pass.
        cx.subscribe(
            &uploader(UploadKind::Customer, cx),
            |this, _, event: &UploadPassFinished, cx| {
                this.deliveries.update(cx, |deliveries, cx| {
                    deliveries.upload_pass_finished(&event.0, cx)
                });
            },
        )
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

    /// Messages above every page: the last error, and a red banner with a
    /// fix button for each archive whose uploads stopped. A banner has no
    /// close button: it goes when a pass succeeds.
    fn banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let error = cx.global::<Shell>().last_error.clone();
        let stopped = status_bar::banners(&cx.global::<Shell>().upload_problems);
        let error = error.map(|error| {
            let message = cx.message(&error);
            banner_row(Alert::error("last-error", message), None)
        });
        let stopped = stopped
            .into_iter()
            .map(|banner| self.stopped_banner(banner, cx));
        error.into_iter().chain(stopped).collect()
    }

    fn stopped_banner(&self, banner: Banner, cx: &mut Context<Self>) -> AnyElement {
        let Banner { kind, problem, fix } = banner;
        let id = ("upload-stopped", kind.index());
        let message = cx.message(
            &Message::new("upload-stopped")
                .arg("problem", cx.message(&Message::from(&problem)).as_ref()),
        );
        let alert = Alert::error(id, message).title(cx.t(archive_key(kind)));
        let button = Button::new(("upload-fix", kind.index()))
            .label(cx.t(fix.label_key()))
            .small()
            .primary()
            .on_click(cx.listener(move |this, _, _, cx| match fix {
                status_bar::Fix::OpenSettings => this.show(Page::Settings, cx),
                status_bar::Fix::Retry => this.upload(Some(kind), cx),
            }));
        banner_row(alert, Some(button))
    }

    /// Runs "Unggah sekarang": every configured archive, or only `only`.
    fn upload(&mut self, only: Option<UploadKind>, cx: &mut Context<Self>) {
        for kind in status_bar::targets(only, configured(cx)) {
            uploader(kind, cx).update(cx, |uploader, cx| uploader.upload_now(cx));
        }
    }

    /// The window's last row: a segment per configured archive, and
    /// "Unggah sekarang" at the right.
    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let configured = configured(cx);
        let mut bar = StatusBar::new().h_8();
        for kind in status_bar::targets(None, configured) {
            bar = bar.child(self.segment(kind, cx));
        }
        bar.right(self.upload_button(configured, cx))
    }

    fn segment(&self, kind: UploadKind, cx: &mut Context<Self>) -> impl IntoElement {
        let uploader = uploader(kind, cx);
        let uploader = uploader.read(cx);
        let stopped = cx.global::<Shell>().upload_problems[kind.index()].is_some();
        let progress = uploader.progress();
        let segment = Segment::new(
            uploader.is_running(),
            progress.map(|p| (p.done, p.total)),
            stopped,
        );
        let line = match segment {
            Segment::Stopped => Some(cx.t("status-stopped")),
            Segment::Uploading { .. } => progress
                .and_then(|progress| {
                    let delivery = progress.delivery.as_ref()?;
                    Some(
                        cx.message(
                            &Message::new("upload-progress")
                                .arg("done", progress.done)
                                .arg("total", progress.total)
                                .arg("name", delivery.customer.as_str())
                                .arg("date", format_date(cx, delivery.delivery_date).as_ref()),
                        ),
                    )
                })
                .or_else(|| Some(cx.t("upload-now-running"))),
            Segment::Idle => Some(
                uploader
                    .last_result()
                    .map(|notice| cx.message(&Message::from(notice)))
                    .unwrap_or_else(|| cx.t("status-idle")),
            ),
        };
        let photo_errors: Vec<SharedString> = uploader
            .photo_errors()
            .iter()
            .map(|notice| cx.message(&Message::from(notice)))
            .collect();
        let theme = cx.theme();
        let (dot, text) = match segment {
            Segment::Stopped => (theme.danger, theme.danger),
            Segment::Uploading { .. } => (theme.primary, theme.foreground),
            Segment::Idle => (theme.success, theme.muted_foreground),
        };
        h_flex()
            .id(("status-segment", kind.index()))
            .gap_2()
            .pr_4()
            .min_w_0()
            .overflow_hidden()
            .child(div().size_2().flex_shrink_0().rounded_full().bg(dot))
            .child(
                Label::new(cx.t(archive_key(kind)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text),
            )
            .children(segment.percent().map(|percent| {
                Progress::new(("status-progress", kind.index()))
                    .w_24()
                    .value(percent)
            }))
            .children(line.map(|line| div().truncate().min_w_0().text_color(text).child(line)))
            .when(
                !photo_errors.is_empty() && segment == Segment::Idle,
                |this| {
                    let text = photo_errors.join("\n");
                    this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
                },
            )
    }

    /// "Unggah sekarang": the main click uploads every configured archive;
    /// the menu, with two archives, uploads just one.
    fn upload_button(&self, configured: [bool; 2], cx: &mut Context<Self>) -> impl IntoElement {
        let running = UploadKind::ALL
            .into_iter()
            .any(|kind| uploader(kind, cx).read(cx).is_running());
        let label = cx.t("upload-now-button");
        let main = Button::new("upload-now")
            .label(label)
            .primary()
            .small()
            .loading(running)
            .tooltip_with_action(
                cx.t("upload-now-tooltip"),
                &UploadAll,
                Some(page::KEY_CONTEXT),
            )
            .on_click(cx.listener(|this, _, _, cx| this.upload(None, cx)));
        let entries: Vec<_> = status_bar::menu_entries(configured)
            .into_iter()
            .map(|kind| (cx.t(archive_key(kind)), status_bar::action_for(kind)))
            .collect();
        let focus = self.focus.clone();
        let dropdown = DropdownButton::new("upload-now-menu")
            .button(main)
            .menu_accessibility_label(cx.t("upload-now-menu"))
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu.action_context(focus.clone());
                for (label, action) in &entries {
                    menu = menu.menu(label.clone(), action.boxed_clone());
                }
                menu
            });
        h_flex().gap_2().child(Kbd::label("Ctrl+U")).child(dropdown)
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

    fn deliveries_page(&self) -> impl IntoElement {
        crate::archive_layout::archive_page(&self.deliveries)
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(self.start_on_boot_section(cx))
            .child(self.language_section(cx))
            .child(self.about_section(cx))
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
            Page::Deliveries => self.deliveries_page().into_any_element(),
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
            .on_action(cx.listener(|this, _: &UploadAll, _, cx| this.upload(None, cx)))
            .on_action(cx.listener(|this, _: &UploadCustomer, _, cx| {
                this.upload(Some(UploadKind::Customer), cx)
            }))
            .on_action(cx.listener(|this, _: &UploadSupplier, _, cx| {
                this.upload(Some(UploadKind::Supplier), cx)
            }))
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
            .child(self.status_bar(cx))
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

/// Which archives can upload, as the uploaders last found out.
fn configured(cx: &App) -> [bool; 2] {
    UploadKind::ALL.map(|kind| uploader(kind, cx).read(cx).is_configured())
}

/// The page name an archive goes by.
fn archive_key(kind: UploadKind) -> &'static str {
    match kind {
        UploadKind::Customer => Page::Deliveries.key(),
        UploadKind::Supplier => Page::SupplierReceipts.key(),
    }
}

/// An alert with its fix button beside it.
fn banner_row(alert: Alert, button: Option<Button>) -> AnyElement {
    h_flex()
        .w_full()
        .gap_2()
        .px_6()
        .pt_4()
        .items_center()
        .child(alert)
        .children(button)
        .into_any_element()
}
