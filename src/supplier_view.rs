use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::label::Label;
use gpui_kit::component::{Sizable, v_flex};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Window,
};
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::settings::{self, Settings};

use crate::deliveries::table_view::{DeliveriesView, OpenSettingsPage, empty_state};
use crate::shell::Translate;
use crate::upload_now_view::{MakeEngine, UploadNowView, UploadPassFinished};

pub struct SupplierView {
    configured: bool,
    upload_now: Option<Entity<UploadNowView>>,
    deliveries: Option<Entity<DeliveriesView>>,
}

impl SupplierView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let configured = Settings::load(&settings::settings_path())
            .ok()
            .and_then(|settings| settings.supplier)
            .is_some();
        if !configured {
            return Self {
                configured,
                upload_now: None,
                deliveries: None,
            };
        }

        let make_engine: MakeEngine = Arc::new(|| {
            settings::supplier_upload_engine()?
                .ok_or_else(|| Notice::new("supplier-not-configured").into())
        });
        let upload_now = cx.new(|cx| UploadNowView::new(crate::shell::UploadKind::Supplier, cx));
        let deliveries = cx.new(|cx| DeliveriesView::new_supplier(make_engine, window, cx));
        cx.subscribe(&upload_now, |this, _, event: &UploadPassFinished, cx| {
            if let Some(deliveries) = &this.deliveries {
                deliveries.update(cx, |deliveries, cx| {
                    deliveries.upload_pass_finished(&event.0, cx)
                });
            }
        })
        .detach();
        Self {
            configured,
            upload_now: Some(upload_now),
            deliveries: Some(deliveries),
        }
    }
}

impl SupplierView {
    /// Puts the focus on the table (or the open detail), so Ctrl+F and F5
    /// work as soon as the page shows.
    pub fn focus_page(&self, window: &mut Window, cx: &mut App) {
        if let Some(deliveries) = &self.deliveries {
            deliveries.update(cx, |deliveries, cx| deliveries.focus_page(window, cx));
        }
    }
}

impl EventEmitter<OpenSettingsPage> for SupplierView {}

impl Render for SupplierView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.configured {
            return v_flex()
                .gap_3()
                .p_6()
                .child(empty_state(
                    cx.t("supplier-not-configured-title"),
                    cx.t("supplier-not-configured"),
                    Button::new("supplier-open-settings")
                        .primary()
                        .small()
                        .label(cx.t("table-open-settings"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettingsPage))),
                ))
                .into_any_element();
        }
        let upload = GroupBox::new()
            .title(Label::new(cx.t("supplier-upload-heading")))
            .child(self.upload_now.clone().expect("configured supplier view"));
        crate::archive_layout::archive_page(
            Some(upload.into_any_element()),
            self.deliveries.as_ref().expect("configured supplier view"),
            cx,
        )
    }
}
