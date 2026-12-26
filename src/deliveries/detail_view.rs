//! The Delivery detail page, opened by Enter or a double click on a row of
//! the archive table. It is a full page, stacked: a breadcrumb, a header with
//! the name, date and status and a toolbar (Verify, "Kosongkan ruang…", the
//! Discord link), then Responsible Staff and Courier (Customer archive only),
//! then the gallery. Esc or Back returns to the table.

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt;
use gpui_kit::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::upload_engine::DeliveryKey;

use super::details_editor::DeliveryDetailsEditor;
use super::free_space_view::FreeSpaceView;
use super::gallery_view::DeliveryGallery;
use super::table_view::{format_date, open_customer_post, status_tag_kind};
use super::{DeliveryRow, breadcrumb_parts, esc_goes_back};
use crate::i18n::Message;
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

actions!(delivery_detail, [GoBack]);

pub(super) const DETAIL_CONTEXT: &str = "DeliveryDetail";

/// Binds Esc to going back to the table.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", GoBack, Some(DETAIL_CONTEXT))]);
}

pub enum DetailEvent {
    /// Staff want the table back.
    Back,
}

pub struct DeliveryDetailView {
    key: DeliveryKey,
    /// The Delivery as of the latest scan; `None` once it left the Proof Folder.
    row: Option<DeliveryRow>,
    supplier: bool,
    /// The verify and free space section, when the view has an engine for it.
    free_space: Option<Entity<FreeSpaceView>>,
    /// The photos of this Delivery in Discord; see [`DeliveryGallery`].
    gallery: Option<Entity<DeliveryGallery>>,
    /// Responsible Staff and Courier; Customer Deliveries only.
    details: Option<Entity<DeliveryDetailsEditor>>,
    /// Keeps the focus on the page so Esc reaches it.
    focus: FocusHandle,
}

impl EventEmitter<DetailEvent> for DeliveryDetailView {}

impl DeliveryDetailView {
    pub fn new(row: DeliveryRow, cx: &mut Context<Self>) -> Self {
        Self::with_kind(row, false, cx)
    }

    pub fn new_supplier(row: DeliveryRow, cx: &mut Context<Self>) -> Self {
        Self::with_kind(row, true, cx)
    }

    /// The page's focus handle: with the focus on it, Esc goes back.
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn with_kind(row: DeliveryRow, supplier: bool, cx: &mut Context<Self>) -> Self {
        Self {
            key: row.key.clone(),
            row: Some(row),
            supplier,
            free_space: None,
            gallery: None,
            details: None,
            focus: cx.focus_handle(),
        }
    }

    /// Adds the verify and free space section.
    pub fn with_free_space(mut self, free_space: Entity<FreeSpaceView>) -> Self {
        self.free_space = Some(free_space);
        self
    }

    /// Adds the photo gallery, loaded through the engines `make_engine` builds.
    pub fn with_gallery(mut self, make_engine: MakeEngine, cx: &mut Context<Self>) -> Self {
        let key = self.key.clone();
        self.gallery = Some(cx.new(|cx| DeliveryGallery::new(key, make_engine, cx)));
        self
    }

    /// Adds the Responsible Staff and Courier section. Supplier Receipts
    /// have no such names.
    pub fn add_details_editor(
        &mut self,
        make_engine: crate::upload_now_view::MakeEngine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.supplier {
            return;
        }
        let key = self.key.clone();
        self.details = Some(cx.new(|cx| DeliveryDetailsEditor::new(key, make_engine, window, cx)));
    }

    /// Takes this Delivery's row from a new scan.
    pub fn refresh(&mut self, rows: &[DeliveryRow], cx: &mut Context<Self>) {
        self.row = rows.iter().find(|row| row.key == self.key).cloned();
        if let Some(free_space) = &self.free_space {
            let gone = self.row.is_none();
            free_space.update(cx, |view, cx| view.set_gone(gone, cx));
        }
        cx.notify();
    }

    fn summary(&self, row: &DeliveryRow, cx: &mut Context<Self>) -> impl IntoElement {
        let key = |customer: &'static str, supplier: &'static str| {
            if self.supplier { supplier } else { customer }
        };
        DescriptionList::horizontal()
            .columns(2)
            .bordered(false)
            .label_width(px(120.))
            .item(
                cx.t(key("delivery-detail-photos", "supplier-detail-photos")),
                row.photo_count.to_string(),
                1,
            )
            .item(
                cx.t(key("delivery-detail-pending", "supplier-detail-pending")),
                row.pending_count.to_string(),
                1,
            )
    }

    /// The archive's page name, the name and the date, as a breadcrumb whose
    /// first part leads back to the table.
    fn breadcrumb(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let archive = cx.t(if self.supplier {
            "page-supplier-receipts"
        } else {
            "page-deliveries"
        });
        let date = format_date(cx, self.key.delivery_date);
        let [archive, name, date] = breadcrumb_parts(&archive, &self.key.customer, &date);
        let back = cx.listener(|_, _, _, cx| cx.emit(DetailEvent::Back));
        Breadcrumb::new()
            .child(BreadcrumbItem::new(archive).on_click(back))
            .child(name)
            .child(date)
    }
}

impl Render for DeliveryDetailView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = |customer: &'static str, supplier: &'static str| {
            if self.supplier { supplier } else { customer }
        };
        let back = Button::new("delivery-detail-back")
            .ghost()
            .small()
            .icon(Icon::new(IconName::ArrowLeft))
            .label(cx.t(key("delivery-detail-back", "supplier-detail-back")))
            .child(Kbd::label("Esc").appearance(false))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailEvent::Back)));
        let navigation = h_flex().gap_3().child(back).child(self.breadcrumb(cx));
        let page = v_flex()
            .key_context(DETAIL_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &GoBack, window, cx| {
                if esc_goes_back(window.has_active_dialog(cx)) {
                    cx.emit(DetailEvent::Back);
                }
            }))
            .w_full()
            .gap_4()
            .child(navigation);

        let Some(row) = self.row.clone() else {
            return page
                .child(
                    Label::new(cx.t(key("delivery-detail-gone", "supplier-detail-gone")))
                        .text_color(cx.theme().muted_foreground),
                )
                // Keeps the result of freeing space in view after the folder went.
                .children(self.free_space.clone());
        };
        let error = row.error.as_ref().map(|notice| {
            v_flex()
                .gap_1()
                .child(Label::new(
                    cx.t(key("delivery-detail-error", "supplier-detail-error")),
                ))
                .child(Label::new(cx.message(&Message::from(notice))).text_color(cx.theme().danger))
        });
        let link = match row.customer_post_url.clone() {
            Some(url) => Button::new("delivery-detail-open-in-discord")
                .primary()
                .small()
                .icon(Icon::new(IconName::ExternalLink))
                .label(cx.t(key(
                    "delivery-detail-open-in-discord",
                    "supplier-detail-open-in-discord",
                )))
                .tooltip(url.clone())
                .on_click(move |_, _, cx| open_customer_post(&url, cx))
                .into_any_element(),
            None => Label::new(cx.t(key("deliveries-not-uploaded", "supplier-not-uploaded")))
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        };
        let title = h_flex()
            .gap_3()
            .flex_wrap()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.key.customer.clone()),
            )
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(format_date(cx, self.key.delivery_date)),
            )
            .child(status_tag_kind(row.status, self.supplier, cx));
        // The toolbar: Verify and Kosongkan ruang… (the free space section)
        // and the link to Discord.
        let toolbar = h_flex()
            .gap_3()
            .flex_wrap()
            .items_start()
            .children(self.free_space.clone())
            .child(link);
        page.child(
            v_flex()
                .gap_3()
                .child(title)
                .child(self.summary(&row, cx))
                .children(error)
                .child(toolbar),
        )
        // Responsible Staff and Courier come before the gallery.
        .children(self.details.clone())
        .children(self.gallery.clone())
    }
}
