//! The layout both archive pages share, Pengiriman and Penerimaan Barang:
//! a page with a definite height, in which the table (or the open Delivery's
//! detail page) fills the page.

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div};

use crate::deliveries::table_view::DeliveriesView;

/// The archive page for `deliveries`: the table, or the open detail page,
/// filling the page.
pub(crate) fn archive_page(deliveries: &Entity<DeliveriesView>) -> AnyElement {
    v_flex()
        .size_full()
        .gap_4()
        .p_6()
        .child(div().flex_1().min_h_0().w_full().child(deliveries.clone()))
        .into_any_element()
}
