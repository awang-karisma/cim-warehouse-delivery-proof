//! The Delivery detail view, opened by selecting a row of the Deliveries
//! table. It shows the Delivery's counts, status and link; Responsible Staff
//! and Courier, the gallery, and verify and free space are added here as
//! further sections in [`DeliveryDetailView::render`].

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;
use warehouse_delivery_proof::upload_engine::DeliveryKey;

use super::DeliveryRow;
use super::details_editor::DeliveryDetailsEditor;
use super::free_space_view::FreeSpaceView;
use super::gallery_view::DeliveryGallery;
use super::table_view::{format_date, open_customer_post, status_tag_kind};
use crate::i18n::Message;
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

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
}

impl EventEmitter<DetailEvent> for DeliveryDetailView {}

impl DeliveryDetailView {
    pub fn new(row: DeliveryRow) -> Self {
        Self::with_kind(row, false)
    }

    pub fn new_supplier(row: DeliveryRow) -> Self {
        Self::with_kind(row, true)
    }

    fn with_kind(row: DeliveryRow, supplier: bool) -> Self {
        Self {
            key: row.key.clone(),
            row: Some(row),
            supplier,
            free_space: None,
            gallery: None,
            details: None,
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
            .columns(1)
            .bordered(false)
            .label_width(px(180.))
            .item(
                cx.t(key("delivery-detail-customer", "supplier-detail-supplier")),
                row.key.customer.clone(),
                1,
            )
            .item(
                cx.t(key(
                    "delivery-detail-delivery-date",
                    "supplier-detail-arrival-date",
                )),
                format_date(cx, row.key.delivery_date),
                1,
            )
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
            .item(
                cx.t(key("delivery-detail-status", "supplier-detail-status")),
                status_tag_kind(row.status, self.supplier, cx).into_any_element(),
                1,
            )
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
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailEvent::Back)));
        let title = format!(
            "{} · {}",
            self.key.customer,
            format_date(cx, self.key.delivery_date)
        );
        let header = h_flex()
            .gap_3()
            .child(back)
            .child(div().text_lg().child(title));

        let Some(row) = self.row.clone() else {
            return v_flex()
                .gap_3()
                .child(header)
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
        v_flex()
            .gap_3()
            .child(header)
            .child(self.summary(&row, cx))
            .children(error)
            .child(div().child(link))
            .children(self.free_space.clone())
            .children(self.gallery.clone())
            .children(self.details.clone())
    }
}
