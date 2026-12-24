//! The Deliveries section of the main window: filters, a GPUI Kit DataTable of
//! the latest scan, and the Delivery detail view of a selected row. The rows,
//! their sorting and their filtering come from the plain functions in
//! [`super`]; this file only renders them.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::date_picker::{DatePicker, DatePickerEvent, DatePickerState, DateTime};
use gpui_kit::component::empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::table::{
    Column, ColumnSort, DataTable, TableDelegate, TableEvent, TableState,
};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex, v_flex};
use gpui_kit::*;
use std::collections::HashMap;

use jiff::civil::Date;
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::proof_forum::CustomerPostId;
use warehouse_delivery_proof::upload_engine::{
    DeliveryDetails, DeliveryKey, EngineError, IdentityProblem, ProofFolderScan, UnplacedReason,
    UploadPassReport,
};

use super::detail_view::{DeliveryDetailView, DetailEvent};
use super::free_space_view::{FreeSpaceFinished, FreeSpaceView};
use super::{
    DeliveryRow, DeliveryStatus, EmptyKind, Query, RowEvent, SortColumn, SortOrder, add_details,
    empty_kind, row_of, row_to_open, rows, visible,
};
use crate::i18n::{self, Language, Message};
use crate::shell::Translate;
use crate::upload_now_view::MakeEngine;

fn unplaced_reason(reason: &UnplacedReason, supplier: bool) -> Message {
    let key = match reason {
        UnplacedReason::Root => "unplaced-reason-root",
        UnplacedReason::CustomerFolder => "unplaced-reason-customer-folder",
        UnplacedReason::InvalidDateFormat => "unplaced-reason-invalid-date-format",
        UnplacedReason::ImpossibleDate => "unplaced-reason-impossible-date",
        UnplacedReason::FutureDate => "unplaced-reason-future-date",
        UnplacedReason::TooDeep => "unplaced-reason-too-deep",
        UnplacedReason::CustomerNameTooLong => "unplaced-reason-customer-name-too-long",
    };
    Message::new(if supplier {
        match key {
            "unplaced-reason-root" => "supplier-unplaced-reason-root",
            "unplaced-reason-customer-folder" => "supplier-unplaced-reason-supplier-folder",
            "unplaced-reason-invalid-date-format" => "supplier-unplaced-reason-invalid-date-format",
            "unplaced-reason-impossible-date" => "supplier-unplaced-reason-impossible-date",
            "unplaced-reason-future-date" => "supplier-unplaced-reason-future-date",
            "unplaced-reason-too-deep" => "supplier-unplaced-reason-too-deep",
            _ => "supplier-unplaced-reason-name-too-long",
        }
    } else {
        key
    })
}

/// A date written out in the active language, e.g. "17 Desember 2026".
pub fn format_date(cx: &App, date: Date) -> SharedString {
    let month = cx.t(i18n::month_key(date));
    cx.message(&i18n::date_message(date, &month))
}

/// Opens a Customer Post in the browser (or the Discord app, if it handles
/// discord.com links).
pub fn open_customer_post(url: &str, cx: &App) {
    cx.open_url(url);
}

actions!(deliveries, [FocusSearch, ScanAgain, OpenSelectedRow]);

const VIEW_CONTEXT: &str = "DeliveriesView";
const TABLE_CONTEXT: &str = "DeliveriesTable";

/// Binds Ctrl+F (search), F5 (scan again) and Enter (open the selected row).
pub fn bind_keys(cx: &mut App) {
    super::detail_view::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-f", FocusSearch, Some(VIEW_CONTEXT)),
        KeyBinding::new("f5", ScanAgain, Some(VIEW_CONTEXT)),
        KeyBinding::new("enter", OpenSelectedRow, Some(TABLE_CONTEXT)),
    ]);
}

/// Asks the window to show the Settings page.
pub struct OpenSettingsPage;

/// An `Empty` state with a message and one button that does what the message
/// says to do.
pub(crate) fn empty_state(
    title: SharedString,
    description: SharedString,
    action: Button,
) -> impl IntoElement {
    Empty::new()
        .header(
            EmptyHeader::new()
                .title(EmptyTitle::new().child(title))
                .description(EmptyDescription::new().child(description)),
        )
        .content(EmptyContent::new().child(action))
}

/// Table columns, in display order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Col {
    Customer,
    DeliveryDate,
    Photos,
    Pending,
    Staff,
    Courier,
    Status,
    Discord,
}

/// The columns of a Customer table; a Supplier table has no Staff or Courier.
fn columns(supplier: bool) -> Vec<Col> {
    let mut columns = vec![Col::Customer, Col::DeliveryDate, Col::Photos, Col::Pending];
    if !supplier {
        columns.extend([Col::Staff, Col::Courier]);
    }
    columns.extend([Col::Status, Col::Discord]);
    columns
}

/// The DataTable's data: every row of the latest scan, and which of them
/// the query shows, in order.
pub struct DeliveriesTable {
    rows: Vec<DeliveryRow>,
    query: Query,
    shown: Vec<usize>,
    supplier: bool,
    columns: Vec<Col>,
}

impl DeliveriesTable {
    fn new(supplier: bool) -> Self {
        Self {
            rows: Vec::new(),
            query: Query::default(),
            shown: Vec::new(),
            supplier,
            columns: columns(supplier),
        }
    }

    fn set_rows(&mut self, rows: Vec<DeliveryRow>) {
        self.rows = rows;
        self.apply();
    }

    fn apply(&mut self) {
        self.shown = visible(&self.rows, &self.query);
    }

    fn row(&self, row_ix: usize) -> Option<&DeliveryRow> {
        self.shown.get(row_ix).map(|&i| &self.rows[i])
    }

    fn sort_of(&self, column: SortColumn) -> ColumnSort {
        match self.query.sort {
            Some((c, SortOrder::Ascending)) if c == column => ColumnSort::Ascending,
            Some((c, SortOrder::Descending)) if c == column => ColumnSort::Descending,
            _ => ColumnSort::Default,
        }
    }
    fn text_key(&self, customer: &'static str, supplier: &'static str) -> &'static str {
        if self.supplier { supplier } else { customer }
    }
}

impl TableDelegate for DeliveriesTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.shown.len()
    }

    fn column(&self, col_ix: usize, cx: &App) -> Column {
        match self.columns[col_ix] {
            Col::Customer => Column::new(
                "customer",
                cx.t(self.text_key("deliveries-column-customer", "supplier-column-supplier")),
            )
            .width(px(220.))
            .sort(self.sort_of(SortColumn::Customer)),
            Col::DeliveryDate => Column::new(
                "delivery-date",
                cx.t(self.text_key(
                    "deliveries-column-delivery-date",
                    "supplier-column-arrival-date",
                )),
            )
            .width(px(170.))
            .sort(self.sort_of(SortColumn::DeliveryDate)),
            Col::Photos => Column::new(
                "photos",
                cx.t(self.text_key("deliveries-column-photos", "supplier-column-photos")),
            )
            .width(px(70.))
            .text_right(),
            Col::Pending => Column::new(
                "pending",
                cx.t(self.text_key("deliveries-column-pending", "supplier-column-pending")),
            )
            .width(px(90.))
            .text_right(),
            Col::Staff => Column::new("staff", cx.t("deliveries-column-staff")).width(px(160.)),
            Col::Courier => {
                Column::new("courier", cx.t("deliveries-column-courier")).width(px(130.))
            }
            Col::Status => Column::new(
                "status",
                cx.t(self.text_key("deliveries-column-status", "supplier-column-status")),
            )
            .width(px(150.)),
            Col::Discord => Column::new(
                "discord",
                cx.t(self.text_key("deliveries-column-discord", "supplier-column-discord")),
            )
            .width(px(110.))
            .selectable(false),
        }
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let column = match self.columns[col_ix] {
            Col::Customer => SortColumn::Customer,
            Col::DeliveryDate => SortColumn::DeliveryDate,
            _ => return,
        };
        self.query.sort = match sort {
            ColumnSort::Ascending => Some((column, SortOrder::Ascending)),
            ColumnSort::Descending => Some((column, SortOrder::Descending)),
            ColumnSort::Default => None,
        };
        self.apply();
        cx.notify();
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.row(row_ix) else {
            return div().into_any_element();
        };
        match self.columns[col_ix] {
            Col::Customer => div().child(row.key.customer.clone()).into_any_element(),
            Col::DeliveryDate => div()
                .child(format_date(cx, row.key.delivery_date))
                .into_any_element(),
            Col::Photos => div().child(row.photo_count.to_string()).into_any_element(),
            Col::Pending => div()
                .child(row.pending_count.to_string())
                .into_any_element(),
            Col::Staff => name_cell(row.responsible_staff.as_deref(), cx),
            Col::Courier => name_cell(row.courier.as_deref(), cx),
            // In a row of their own, so the tag and the link keep their width.
            Col::Status => h_flex()
                .child(status_tag_kind(row.status, self.supplier, cx))
                .into_any_element(),
            Col::Discord => match row.customer_post_url.clone() {
                Some(url) => h_flex()
                    .child(
                        Button::new(("open-in-discord", row_ix))
                            .link()
                            .small()
                            .icon(Icon::new(IconName::ExternalLink))
                            .label(cx.t(self.text_key(
                                "deliveries-open-in-discord",
                                "supplier-open-in-discord",
                            )))
                            .tooltip(url.clone())
                            .on_click(move |_, _, cx| {
                                // The link, not the row: don't open the detail view too.
                                cx.stop_propagation();
                                open_customer_post(&url, cx);
                            }),
                    )
                    .into_any_element(),
                None => div()
                    .text_color(cx.theme().muted_foreground)
                    .child("—")
                    .into_any_element(),
            },
        }
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, cx: &App) -> String {
        let Some(row) = self.row(row_ix) else {
            return String::new();
        };
        match self.columns[col_ix] {
            Col::Customer => row.key.customer.clone(),
            Col::DeliveryDate => format_date(cx, row.key.delivery_date).to_string(),
            Col::Photos => row.photo_count.to_string(),
            Col::Pending => row.pending_count.to_string(),
            Col::Staff => row.responsible_staff.clone().unwrap_or_default(),
            Col::Courier => row.courier.clone().unwrap_or_default(),
            Col::Status => cx.t(row.status.key()).to_string(),
            Col::Discord => row.customer_post_url.clone().unwrap_or_default(),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, cx: &App) -> Option<SharedString> {
        Some(self.cell_text(row_ix, col_ix, cx).into())
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let key = if self.rows.is_empty() {
            self.text_key("deliveries-empty", "supplier-empty")
        } else {
            self.text_key("deliveries-none-match", "supplier-none-match")
        };
        h_flex()
            .size_full()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child(cx.t(key))
    }
}

/// A Staff or Courier cell: the name, or a dash when none is set.
fn name_cell(name: Option<&str>, cx: &App) -> AnyElement {
    match name {
        Some(name) => div().child(name.to_string()).into_any_element(),
        None => div()
            .text_color(cx.theme().muted_foreground)
            .child("—")
            .into_any_element(),
    }
}

/// The notice text of an identity problem, with Customer or Supplier wording.
fn identity_key(problem: &IdentityProblem, supplier: bool) -> &'static str {
    match (problem, supplier) {
        (IdentityProblem::MissingMarker, false) => "identity-missing-marker",
        (IdentityProblem::MissingMarker, true) => "supplier-identity-missing-marker",
        (IdentityProblem::AlteredMarker, false) => "identity-altered-marker",
        (IdentityProblem::AlteredMarker, true) => "supplier-identity-altered-marker",
        (IdentityProblem::DuplicatePost, false) => "identity-duplicate-post",
        (IdentityProblem::DuplicatePost, true) => "supplier-identity-duplicate-post",
        (IdentityProblem::UnknownPost, false) => "identity-unknown-post",
        (IdentityProblem::UnknownPost, true) => "supplier-identity-unknown-post",
        (IdentityProblem::AmbiguousHistory, false) => "identity-ambiguous-history",
        (IdentityProblem::AmbiguousHistory, true) => "supplier-identity-ambiguous-history",
        (IdentityProblem::UnresolvedCustomer, false) => "identity-unresolved-customer",
        (IdentityProblem::UnresolvedCustomer, true) => "supplier-identity-unresolved",
        (IdentityProblem::MissingFolder, false) => "identity-missing-folder",
        (IdentityProblem::MissingFolder, true) => "supplier-identity-missing-folder",
        (IdentityProblem::Renamed { .. }, false) => "identity-renamed",
        (IdentityProblem::Renamed { .. }, true) => "supplier-identity-renamed",
    }
}

pub(crate) fn status_tag_kind(status: DeliveryStatus, supplier: bool, cx: &App) -> Tag {
    let tag = match status {
        DeliveryStatus::Uploaded => Tag::success(),
        DeliveryStatus::Pending => Tag::warning(),
        DeliveryStatus::Error => Tag::danger(),
        DeliveryStatus::Empty => Tag::secondary(),
    };
    let key = if supplier {
        match status {
            DeliveryStatus::Uploaded => "supplier-status-uploaded",
            DeliveryStatus::Pending => "supplier-status-pending",
            DeliveryStatus::Error => "supplier-status-error",
            DeliveryStatus::Empty => "supplier-status-empty",
        }
    } else {
        status.key()
    };
    tag.small().child(cx.t(key))
}

/// Reads each Delivery's Responsible Staff and Courier. A Delivery whose
/// names can't be read shows none rather than failing the whole table.
fn read_details(
    engine: &warehouse_delivery_proof::upload_engine::UploadEngine,
    scan: &ProofFolderScan,
) -> HashMap<DeliveryKey, DeliveryDetails> {
    scan.deliveries
        .iter()
        .filter_map(|delivery| {
            let key = DeliveryKey {
                customer: delivery.customer.clone(),
                delivery_date: delivery.delivery_date,
            };
            match engine.delivery_details(&key) {
                Ok(details) => Some((key, details)),
                Err(error) => {
                    log::warn!("could not read the names of {key:?}: {error}");
                    None
                }
            }
        })
        .collect()
}

pub struct DeliveriesView {
    make_engine: MakeEngine,
    table: Entity<TableState<DeliveriesTable>>,
    customer_filter: Entity<InputState>,
    date_filter: Entity<DatePickerState>,
    detail: Option<Entity<DeliveryDetailView>>,
    /// The Delivery whose detail is open, to select its row again on return.
    opened: Option<DeliveryKey>,
    /// Responsible Staff and Courier per Delivery, read with the latest scan.
    details: HashMap<DeliveryKey, DeliveryDetails>,
    /// The latest scan, kept to rebuild the rows when the pass result changes.
    scan: Option<ProofFolderScan>,
    /// The error the last upload pass stopped with, if it did.
    failure: Option<EngineError>,
    /// Why the latest scan failed.
    scan_error: Option<Notice>,
    scanning: bool,
    /// A scan was asked for while one ran.
    rescan: bool,
    /// The language the column titles and placeholders were last set in.
    language: Option<Language>,
    supplier: bool,
    _subscriptions: Vec<Subscription>,
}

impl DeliveriesView {
    /// Builds the section and starts the first scan.
    pub fn new(make_engine: MakeEngine, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_kind(make_engine, window, cx, false)
    }

    pub fn new_supplier(
        make_engine: MakeEngine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_kind(make_engine, window, cx, true)
    }

    fn new_kind(
        make_engine: MakeEngine,
        window: &mut Window,
        cx: &mut Context<Self>,
        supplier: bool,
    ) -> Self {
        let table = cx.new(|cx| {
            TableState::new(DeliveriesTable::new(supplier), window, cx)
                .col_movable(false)
                .row_selectable(true)
        });
        let customer_filter = cx.new(|cx| InputState::new(window, cx));
        let date_filter = cx.new(|cx| DatePickerState::range(window, cx).date_format("%d/%m/%Y"));
        let subscriptions = vec![
            cx.subscribe_in(&table, window, |this, _, event: &TableEvent, window, cx| {
                // Arrow keys and a single click only select; Enter and a double
                // click open the detail.
                match event {
                    TableEvent::SelectRow(row_ix) => {
                        this.row_event(RowEvent::Selected(*row_ix), window, cx)
                    }
                    TableEvent::DoubleClickedRow(row_ix) => {
                        this.row_event(RowEvent::DoubleClicked(*row_ix), window, cx)
                    }
                    _ => {}
                }
            }),
            cx.subscribe(&customer_filter, |this, input, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let text = input.read(cx).value().to_string();
                    this.update_query(cx, |query| query.customer = text);
                }
            }),
            cx.subscribe(&date_filter, |this, _, event: &DatePickerEvent, cx| {
                let DatePickerEvent::Change(value) = event;
                let (from, to) = (value.start(), value.end());
                this.update_query(cx, |query| {
                    query.from = from.map(|d| d.date());
                    query.to = to.map(|d| d.date());
                });
            }),
        ];
        let mut view = Self {
            make_engine,
            table,
            customer_filter,
            date_filter,
            detail: None,
            opened: None,
            details: HashMap::new(),
            scan: None,
            failure: None,
            scan_error: None,
            scanning: false,
            rescan: false,
            language: None,
            supplier,
            _subscriptions: subscriptions,
        };
        view.scan(cx);
        view
    }

    /// The archive this view shows, for its identity attention.
    fn upload_kind(&self) -> crate::shell::UploadKind {
        if self.supplier {
            crate::shell::UploadKind::Supplier
        } else {
            crate::shell::UploadKind::Customer
        }
    }

    /// Scans the Proof Folder off the UI thread and refreshes the table.
    pub fn scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            self.rescan = true;
            return;
        }
        self.scanning = true;
        self.scan_error = None;
        cx.notify();
        let make_engine = self.make_engine.clone();
        let supplier = self.supplier;
        cx.spawn(async move |this, cx| {
            let scan = cx
                .background_executor()
                .spawn(async move {
                    let engine = make_engine()?;
                    let scan = engine.scan()?;
                    let details = if supplier {
                        HashMap::new()
                    } else {
                        read_details(&engine, &scan)
                    };
                    Ok((scan, details))
                })
                .await;
            this.update(cx, |view, cx| {
                view.scanning = false;
                match scan {
                    Ok((mut scan, details)) => {
                        view.details = details;
                        crate::shell::update_identity_attention(
                            view.upload_kind(),
                            Ok(
                                warehouse_delivery_proof::upload_engine::IdentityAttentionScan {
                                    identity_warnings: scan.identity_warnings.clone(),
                                    customer_name_warnings: scan.customer_name_warnings.clone(),
                                    identity_candidates: scan.identity_candidates.clone(),
                                    customer_name_warning_error: scan
                                        .customer_name_warning_error
                                        .clone(),
                                },
                            ),
                            cx,
                        );
                        if scan.customer_name_warning_error.is_some()
                            && let Some(old) = &view.scan
                        {
                            scan.customer_name_warnings
                                .clone_from(&old.customer_name_warnings);
                            scan.identity_candidates
                                .clone_from(&old.identity_candidates);
                        }
                        view.scan = Some(scan);
                        view.scan_error = None;
                    }
                    Err::<_, EngineError>(error) => {
                        crate::shell::update_identity_attention(
                            view.upload_kind(),
                            Err(error.clone()),
                            cx,
                        );
                        view.scan_error = Some(error.notice().clone());
                    }
                }
                view.refresh_rows(cx);
                if std::mem::take(&mut view.rescan) {
                    view.scan(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn decide_rename(&mut self, customer: String, update_discord: bool, cx: &mut Context<Self>) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine()
                        .and_then(|engine| engine.decide_customer_rename(&customer, update_discord))
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn decide_similar(
        &mut self,
        customer: String,
        post: Option<CustomerPostId>,
        cx: &mut Context<Self>,
    ) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine()
                        .and_then(|engine| engine.decide_similar_customer(&customer, post.as_ref()))
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn restore_marker(&mut self, customer: String, cx: &mut Context<Self>) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine().and_then(|engine| engine.restore_customer_marker(&customer))
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn resolve_identity(&mut self, customer: String, post: CustomerPostId, cx: &mut Context<Self>) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine()
                        .and_then(|engine| engine.resolve_customer_identity(&customer, &post))
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn resolve_history(
        &mut self,
        historical: String,
        customer: String,
        post: CustomerPostId,
        cx: &mut Context<Self>,
    ) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine().and_then(|engine| {
                        engine.resolve_historical_identity(&historical, &customer, &post)
                    })
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn acknowledge_missing(&mut self, customer: String, cx: &mut Context<Self>) {
        let make_engine = self.make_engine.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    make_engine().and_then(|engine| engine.acknowledge_missing_customer(&customer))
                })
                .await;
            this.update(cx, |view, cx| match result {
                Ok(()) => view.scan(cx),
                Err(error) => {
                    view.scan_error = Some(error.notice().clone());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// After an upload pass: remembers where it stopped, if it did, and rescans.
    pub fn upload_pass_finished(
        &mut self,
        result: &Result<UploadPassReport, EngineError>,
        cx: &mut Context<Self>,
    ) {
        self.failure = result.as_ref().err().cloned();
        self.scan(cx);
    }

    fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        let mut rows = self
            .scan
            .as_ref()
            .map(|scan| rows(scan, self.failure.as_ref()))
            .unwrap_or_default();
        add_details(&mut rows, &self.details);
        if let Some(detail) = &self.detail {
            detail.update(cx, |detail, cx| detail.refresh(&rows, cx));
        }
        self.table.update(cx, |table, cx| {
            table.delegate_mut().set_rows(rows);
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    fn update_query(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Query)) {
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            change(&mut delegate.query);
            delegate.apply();
            table.clear_selection(cx);
            cx.notify();
        });
        cx.notify();
    }

    fn open_detail(&mut self, row_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.table.read(cx).delegate().row(row_ix).cloned() else {
            return;
        };
        let key = row.key.clone();
        let free_space = cx.new(|_| FreeSpaceView::new(row.key.clone(), self.make_engine.clone()));
        self._subscriptions.push(
            cx.subscribe(&free_space, |this, _, _: &FreeSpaceFinished, cx| {
                this.scan(cx)
            }),
        );
        let make_engine = self.make_engine.clone();
        let detail = cx.new(|cx| {
            let view = if self.supplier {
                DeliveryDetailView::new_supplier(row, cx)
            } else {
                DeliveryDetailView::new(row, cx)
            };
            view.with_free_space(free_space)
                .with_gallery(make_engine, cx)
        });
        let make_engine = self.make_engine.clone();
        detail.update(cx, |detail, cx| {
            detail.add_details_editor(make_engine, window, cx)
        });
        let subscription = cx.subscribe_in(
            &detail,
            window,
            |this, _, event: &DetailEvent, window, cx| match event {
                DetailEvent::Back => this.close_detail(window, cx),
            },
        );
        self._subscriptions.push(subscription);
        // Esc goes back only while the page has the focus.
        let focus = detail.read(cx).focus_handle();
        window.focus(&focus, cx);
        self.opened = Some(key);
        self.detail = Some(detail);
        cx.notify();
    }

    /// Whether a Delivery's detail page replaces the table.
    pub fn detail_open(&self) -> bool {
        self.detail.is_some()
    }

    /// Puts the focus on the table (or the open detail page), so Ctrl+F, F5,
    /// the arrow keys and Esc work as soon as the page shows.
    pub fn focus_page(&self, window: &mut Window, cx: &mut App) {
        let focus = match &self.detail {
            Some(detail) => detail.read(cx).focus_handle(),
            None => self.table.read(cx).focus_handle(cx),
        };
        window.focus(&focus, cx);
    }

    /// Applies what staff did to a row: opens the detail when the rule says so.
    fn row_event(&mut self, event: RowEvent, window: &mut Window, cx: &mut Context<Self>) {
        let table = self.table.read(cx);
        let open = row_to_open(event, table.selected_row(), table.delegate().shown.len());
        if let Some(row_ix) = open {
            self.open_detail(row_ix, window, cx);
        }
    }

    /// Back from the detail: the Delivery's row is selected again, scrolled
    /// into view, and has the focus, so the arrow keys carry on from it.
    fn close_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.detail = None;
        let opened = self.opened.take();
        let focus = self.table.update(cx, |table, cx| {
            let delegate = table.delegate();
            let row = opened.and_then(|key| row_of(&delegate.rows, &delegate.shown, &key));
            match row {
                Some(row_ix) => {
                    table.set_selected_row(row_ix, cx);
                    table.scroll_to_row(row_ix, cx);
                }
                None => table.clear_selection(cx),
            }
            table.focus_handle(cx)
        });
        window.focus(&focus, cx);
        // The names may have been saved in the detail.
        self.scan(cx);
        cx.notify();
    }

    /// Re-titles the columns and the filter placeholder after a language switch.
    fn retranslate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let language = crate::shell::language(cx);
        if self.language == Some(language) {
            return;
        }
        self.language = Some(language);
        let placeholder = cx.t(if self.supplier {
            "supplier-filter-supplier"
        } else {
            "deliveries-filter-customer"
        });
        self.customer_filter.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx)
        });
        self.table.update(cx, |table, cx| table.refresh(cx));
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .child(
                div().w_full().min_w(px(200.)).max_w(px(280.)).child(
                    Input::new(&self.customer_filter)
                        .small()
                        .cleanable(true)
                        .suffix(Kbd::label("Ctrl+F").appearance(false)),
                ),
            )
            .child(
                div().w_full().min_w(px(200.)).max_w(px(280.)).child(
                    DatePicker::new(&self.date_filter)
                        .small()
                        .cleanable(true)
                        .number_of_months(2)
                        .placeholder(cx.t(if self.supplier {
                            "supplier-filter-dates"
                        } else {
                            "deliveries-filter-dates"
                        })),
                ),
            )
            .child(div().flex_1())
            .child(
                Button::new("scan-again")
                    .small()
                    .outline()
                    .icon(Icon::new(IconName::RefreshCw))
                    .label(cx.t(if self.supplier {
                        "supplier-scan-button"
                    } else {
                        "deliveries-scan-button"
                    }))
                    .child(Kbd::label("F5").appearance(false))
                    .tooltip_with_action(
                        cx.t("table-shortcut-rescan"),
                        &ScanAgain,
                        Some(VIEW_CONTEXT),
                    )
                    .loading(self.scanning)
                    .on_click(cx.listener(|view, _, _, cx| view.scan(cx))),
            )
    }

    /// Takes the filters off, so the hidden Deliveries show again.
    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.customer_filter
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.date_filter.update(cx, |picker, cx| {
            picker.set_date_time(DateTime::Range(None, None), window, cx)
        });
        self.update_query(cx, |query| {
            query.customer.clear();
            query.from = None;
            query.to = None;
        });
    }

    /// What replaces the table when it has no rows: what happened, and a
    /// button that does the next thing.
    fn empty_view(&self, kind: EmptyKind, cx: &mut Context<Self>) -> AnyElement {
        let supplier = self.supplier;
        match kind {
            EmptyKind::ScanFailed => {
                let problem = self
                    .scan_error
                    .as_ref()
                    .map(|notice| cx.message(&Message::from(notice)))
                    .unwrap_or_default();
                empty_state(
                    cx.t("table-scan-failed-title"),
                    problem,
                    Button::new("empty-open-settings")
                        .primary()
                        .small()
                        .label(cx.t("table-open-settings"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettingsPage))),
                )
                .into_any_element()
            }
            EmptyKind::NoDeliveries => empty_state(
                cx.t(if supplier {
                    "supplier-empty-title"
                } else {
                    "deliveries-empty-title"
                }),
                cx.t(if supplier {
                    "supplier-empty-description"
                } else {
                    "deliveries-empty-description"
                }),
                Button::new("empty-scan-again")
                    .primary()
                    .small()
                    .icon(Icon::new(IconName::RefreshCw))
                    .label(cx.t(if supplier {
                        "supplier-scan-button"
                    } else {
                        "deliveries-scan-button"
                    }))
                    .on_click(cx.listener(|view, _, _, cx| view.scan(cx))),
            )
            .into_any_element(),
            EmptyKind::NoMatch => empty_state(
                cx.t("table-no-match-title"),
                cx.t(if supplier {
                    "supplier-none-match"
                } else {
                    "deliveries-none-match"
                }),
                Button::new("empty-clear-filters")
                    .primary()
                    .small()
                    .label(cx.t("table-clear-filters"))
                    .on_click(cx.listener(|view, _, window, cx| view.clear_filters(window, cx))),
            )
            .into_any_element(),
        }
    }

    /// The empty state that replaces the table, if there is one.
    fn empty_kind(&self, cx: &App) -> Option<EmptyKind> {
        let table = self.table.read(cx).delegate();
        empty_kind(
            table.rows.len(),
            table.shown.len(),
            self.scan_error.is_some(),
            self.scanning,
        )
    }

    fn shows_empty_state(&self, cx: &App) -> bool {
        self.empty_kind(cx) == Some(EmptyKind::ScanFailed)
    }

    fn status_line(&self, cx: &mut Context<Self>) -> Option<Label> {
        if let Some(error) = &self.scan_error
            && !self.shows_empty_state(cx)
        {
            return Some(
                Label::new(cx.message(&Message::from(error))).text_color(cx.theme().danger),
            );
        }
        if self.scanning {
            return Some(Label::new(cx.t(if self.supplier {
                "supplier-scanning"
            } else {
                "deliveries-scanning"
            })));
        }
        let table = self.table.read(cx).delegate();
        let total = table.rows.len();
        (total > 0).then(|| {
            Label::new(
                cx.message(
                    &Message::new(if self.supplier {
                        "supplier-shown"
                    } else {
                        "deliveries-shown"
                    })
                    .arg("shown", table.shown.len())
                    .arg("total", total),
                ),
            )
            .text_color(cx.theme().muted_foreground)
        })
    }

    fn scan_issues(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let scan = self.scan.as_ref();
        let mut section = v_flex()
            .gap_2()
            .child(div().text_lg().child(cx.t(if self.supplier {
                "supplier-unplaced-heading"
            } else {
                "unplaced-heading"
            })));
        if let Some(scan) = scan {
            if scan.unplaced_photos.is_empty() {
                section = section.child(Label::new(cx.t(if self.supplier {
                    "supplier-unplaced-empty"
                } else {
                    "unplaced-empty"
                })));
            }
            for photo in &scan.unplaced_photos {
                section = section.child(
                    v_flex()
                        .gap_1()
                        .child(div().child(photo.path.to_string_lossy().into_owned()))
                        .child(
                            Label::new(cx.message(&unplaced_reason(&photo.reason, self.supplier)))
                                .text_color(cx.theme().muted_foreground),
                        ),
                );
            }
            if let Some(error) = &scan.customer_name_warning_error {
                let problem = cx.message(&Message::from(error.notice()));
                section = section.child(
                    Label::new(
                        cx.message(
                            &Message::new("customer-warning-lookup-error")
                                .arg("problem", problem.as_ref()),
                        ),
                    )
                    .text_color(cx.theme().danger),
                );
            }
            for (index, warning) in scan.customer_name_warnings.iter().enumerate() {
                let mut row = v_flex().gap_2().child(
                    Label::new(
                        cx.message(
                            &Message::new("customer-name-warning")
                                .arg("customer", warning.customer.as_str())
                                .arg("existing", warning.existing_title.as_str()),
                        ),
                    )
                    .text_color(cx.theme().warning),
                );
                for (candidate_index, candidate) in scan
                    .identity_candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, candidate)| candidate.title == warning.existing_title)
                {
                    let customer = warning.customer.clone();
                    let post = candidate.id.clone();
                    let label = cx.message(
                        &Message::new("identity-link-post")
                            .arg("title", candidate.title.as_str())
                            .arg("id", candidate.id.0.as_str()),
                    );
                    row = row.child(
                        Button::new((
                            "similar-link",
                            index * scan.identity_candidates.len() + candidate_index,
                        ))
                        .small()
                        .label(label)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.decide_similar(customer.clone(), Some(post.clone()), cx)
                        })),
                    );
                }
                let customer = warning.customer.clone();
                row = row.child(
                    Button::new(("similar-create", index))
                        .small()
                        .label(cx.t("intake-create-customer"))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.decide_similar(customer.clone(), None, cx)
                        })),
                );
                section = section.child(row);
            }
            for (index, warning) in scan.identity_warnings.iter().enumerate() {
                let key = identity_key(&warning.problem, self.supplier);
                let mut row = v_flex().gap_2().child(
                    Label::new(
                        cx.message(
                            &Message::new(key)
                                .arg("customer", warning.customer.as_str())
                                .arg(
                                    "old",
                                    match &warning.problem {
                                        IdentityProblem::Renamed { old_name, .. } => {
                                            old_name.as_str()
                                        }
                                        _ => "",
                                    },
                                ),
                        ),
                    )
                    .text_color(cx.theme().warning),
                );
                if let IdentityProblem::Renamed { kept, .. } = &warning.problem {
                    let customer = warning.customer.clone();
                    row = row.child(
                        Button::new(("rename-discord", index))
                            .small()
                            .label(cx.t(if self.supplier {
                                "supplier-identity-update-discord"
                            } else {
                                "identity-update-discord"
                            }))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.decide_rename(customer.clone(), true, cx)
                            })),
                    );
                    if !kept {
                        let customer = warning.customer.clone();
                        row = row.child(
                            Button::new(("keep-discord", index))
                                .small()
                                .label(cx.t("identity-keep-discord"))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.decide_rename(customer.clone(), false, cx)
                                })),
                        );
                    }
                }
                if warning.can_restore {
                    let customer = warning.customer.clone();
                    row = row.child(
                        Button::new(("restore-marker", index))
                            .small()
                            .label(cx.t("identity-restore"))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.restore_marker(customer.clone(), cx)
                            })),
                    );
                }
                if matches!(
                    warning.problem,
                    IdentityProblem::AmbiguousHistory
                        | IdentityProblem::UnresolvedCustomer
                        | IdentityProblem::UnknownPost
                ) {
                    for (candidate_index, candidate) in scan.identity_candidates.iter().enumerate()
                    {
                        let customer = warning.customer.clone();
                        let post = candidate.id.clone();
                        let label = cx.message(
                            &Message::new("identity-link-post")
                                .arg("title", candidate.title.as_str())
                                .arg("id", candidate.id.0.as_str()),
                        );
                        row = row.child(
                            Button::new((
                                "resolve-identity",
                                index * scan.identity_candidates.len() + candidate_index,
                            ))
                            .small()
                            .label(label)
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.resolve_identity(customer.clone(), post.clone(), cx);
                                },
                            )),
                        );
                    }
                }
                if warning.problem == IdentityProblem::MissingFolder {
                    let historical = warning.customer.clone();
                    row = row.child(
                        Button::new(("acknowledge-missing", index))
                            .small()
                            .label(cx.t("identity-acknowledge-missing"))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.acknowledge_missing(historical.clone(), cx)
                            })),
                    );
                    for (customer_index, customer) in scan.customer_names.iter().enumerate() {
                        for (candidate_index, candidate) in
                            scan.identity_candidates.iter().enumerate()
                        {
                            let historical = warning.customer.clone();
                            let customer = customer.clone();
                            let post = candidate.id.clone();
                            let label = cx.message(
                                &Message::new("identity-link-history")
                                    .arg("folder", customer.as_str())
                                    .arg("title", candidate.title.as_str())
                                    .arg("id", candidate.id.0.as_str()),
                            );
                            let id = (index * scan.customer_names.len() + customer_index)
                                * scan.identity_candidates.len()
                                + candidate_index;
                            row = row.child(
                                Button::new(("resolve-history", id))
                                    .small()
                                    .label(label)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.resolve_history(
                                            historical.clone(),
                                            customer.clone(),
                                            post.clone(),
                                            cx,
                                        )
                                    })),
                            );
                        }
                    }
                }
                section = section.child(row);
            }
        }
        section
    }
}

impl EventEmitter<OpenSettingsPage> for DeliveriesView {}

impl Render for DeliveriesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.retranslate(window, cx);
        if let Some(detail) = &self.detail {
            // A page of its own, as tall as the content, scrolling by itself.
            return div()
                .size_full()
                .p_4()
                .overflow_y_scrollbar()
                .child(detail.clone())
                .into_any_element();
        }
        let body = match self.empty_kind(cx) {
            Some(kind) => self.empty_view(kind, cx),
            None => div()
                .key_context(TABLE_CONTEXT)
                .size_full()
                .on_action(cx.listener(|view, _: &OpenSelectedRow, window, cx| {
                    view.row_event(RowEvent::Enter, window, cx)
                }))
                .child(DataTable::new(&self.table).stripe(true).small())
                .into_any_element(),
        };
        let view = v_flex()
            .key_context(VIEW_CONTEXT)
            .on_action(cx.listener(|view, _: &FocusSearch, window, cx| {
                let handle = view.customer_filter.focus_handle(cx);
                window.focus(&handle, cx);
            }))
            .on_action(cx.listener(|view, _: &ScanAgain, _, cx| view.scan(cx)))
            .size_full()
            // Notices below the table are reached by scrolling the page.
            .overflow_y_scrollbar()
            .gap_3()
            .p_4()
            .child(self.toolbar(cx))
            // The archive page has a definite height: the table takes what is left.
            .child(div().flex_1().min_h(px(280.)).child(body))
            .children(self.status_line(cx))
            .child(self.scan_issues(cx));
        view.into_any_element()
    }
}
