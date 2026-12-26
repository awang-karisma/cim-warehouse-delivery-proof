use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Sizable, v_flex};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Window,
};
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::settings::{self, Settings};

use crate::deliveries::table_view::{DeliveriesView, OpenSettingsPage, empty_state};
use crate::shell::Translate;
use crate::shell::UploadKind;
use crate::upload_now_view::{MakeEngine, UploadPassFinished};

pub struct SupplierView {
    configured: bool,
    deliveries: Option<Entity<DeliveriesView>>,
}

impl SupplierView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let configured = Settings::load(&settings::settings_path())
            .ok()
            .is_some_and(|settings| settings.supplier_archive().is_some());
        if !configured {
            return Self {
                configured,
                deliveries: None,
            };
        }

        let make_engine: MakeEngine = Arc::new(|| {
            settings::supplier_upload_engine()?
                .ok_or_else(|| Notice::new("supplier-not-configured").into())
        });
        let deliveries = cx.new(|cx| DeliveriesView::new_supplier(make_engine, window, cx));
        cx.subscribe(
            &crate::shell::uploader(UploadKind::Supplier, cx),
            |this, _, event: &UploadPassFinished, cx| {
                if let Some(deliveries) = &this.deliveries {
                    deliveries.update(cx, |deliveries, cx| {
                        deliveries.upload_pass_finished(&event.0, cx)
                    });
                }
            },
        )
        .detach();
        Self {
            configured,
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

    /// Scans the Supplier Folder again, e.g. after an Attention Item of this
    /// archive was resolved.
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        if let Some(deliveries) = &self.deliveries {
            deliveries.update(cx, |deliveries, cx| deliveries.scan(cx));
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
        crate::archive_layout::archive_page(
            self.deliveries.as_ref().expect("configured supplier view"),
        )
    }
}
