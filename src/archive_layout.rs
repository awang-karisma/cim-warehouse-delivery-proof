//! The layout both archive pages share, Pengiriman and Penerimaan Barang:
//! a page with a definite height, in which the table (or the open Delivery's
//! detail page) fills what the upload block above it leaves.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, div};

use crate::deliveries::table_view::DeliveriesView;

/// The archive page for `deliveries`, with `upload` above the table. The
/// upload block gives way while a detail page is open, so the detail has the
/// whole page.
pub(crate) fn archive_page(
    upload: Option<AnyElement>,
    deliveries: &Entity<DeliveriesView>,
    cx: &App,
) -> AnyElement {
    let detail_open = deliveries.read(cx).detail_open();
    let upload = upload.filter(|_| !detail_open);
    v_flex()
        .size_full()
        .gap_4()
        .p_6()
        .children(upload.map(|upload| h_flex().child(div().w_full().child(upload))))
        .child(div().flex_1().min_h_0().w_full().child(deliveries.clone()))
        .into_any_element()
}
