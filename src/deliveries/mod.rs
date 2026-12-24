//! The Deliveries table and the Delivery detail view of the main window.
//!
//! This module holds the plain part, with no GPUI: the table's rows built from
//! the engine's scan, and the sorting and filtering staff apply to them.
//! [`table_view`] renders them with GPUI Kit's DataTable and [`detail_view`]
//! shows one Delivery.

pub mod detail_view;
pub mod details_editor;
pub mod free_space_view;
pub mod gallery_view;
pub mod table_view;

use std::cmp::Ordering;
use std::collections::HashMap;

use jiff::civil::Date;
use warehouse_delivery_proof::notice::Notice;
use warehouse_delivery_proof::upload_engine::{
    DeliveryDetails, DeliveryKey, EngineError, ProofFolderScan,
};

/// Where a Delivery stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryStatus {
    /// Every photo is in Discord.
    Uploaded,
    /// Some photos still wait to be uploaded.
    Pending,
    /// The last upload pass stopped at this Delivery; its photos are still Pending.
    Error,
    /// The Delivery Folder holds no Proof Photos.
    Empty,
}

impl DeliveryStatus {
    /// Catalog key of the status text.
    pub fn key(self) -> &'static str {
        match self {
            DeliveryStatus::Uploaded => "deliveries-status-uploaded",
            DeliveryStatus::Pending => "deliveries-status-pending",
            DeliveryStatus::Error => "deliveries-status-error",
            DeliveryStatus::Empty => "deliveries-status-empty",
        }
    }
}

/// One row of the Deliveries table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryRow {
    pub key: DeliveryKey,
    /// Proof Photos in the Delivery Folder, Pending or uploaded.
    pub photo_count: usize,
    pub pending_count: usize,
    pub status: DeliveryStatus,
    /// Opens the Customer Post in Discord; `None` for a Delivery never uploaded.
    pub customer_post_url: Option<String>,
    /// Why the last upload pass stopped at this Delivery.
    pub error: Option<Notice>,
    /// The Responsible Staff and Courier set on the Delivery. Filled in by
    /// [`add_details`]; always `None` for a Supplier Receipt.
    pub responsible_staff: Option<String>,
    pub courier: Option<String>,
}

/// The rows for every Delivery in `scan`, in scan order. `failure` is the
/// error the last upload pass stopped with, if it did.
pub fn rows(scan: &ProofFolderScan, failure: Option<&EngineError>) -> Vec<DeliveryRow> {
    scan.deliveries
        .iter()
        .map(|delivery| {
            let key = DeliveryKey {
                customer: delivery.customer.clone(),
                delivery_date: delivery.delivery_date,
            };
            let pending_count = delivery.pending_photos.len();
            let photo_count = pending_count + delivery.uploaded_photos.len();
            let error = failure
                .filter(|f| pending_count > 0 && f.delivery() == Some(&key))
                .map(|f| f.notice().clone());
            let status = if error.is_some() {
                DeliveryStatus::Error
            } else if pending_count > 0 {
                DeliveryStatus::Pending
            } else if photo_count > 0 {
                DeliveryStatus::Uploaded
            } else {
                DeliveryStatus::Empty
            };
            DeliveryRow {
                key,
                photo_count,
                pending_count,
                status,
                customer_post_url: delivery.customer_post_url.clone(),
                error,
                responsible_staff: None,
                courier: None,
            }
        })
        .collect()
}

/// Sets each row's Responsible Staff and Courier from `details`.
pub fn add_details(rows: &mut [DeliveryRow], details: &HashMap<DeliveryKey, DeliveryDetails>) {
    for row in rows {
        if let Some(details) = details.get(&row.key) {
            row.responsible_staff.clone_from(&details.responsible_staff);
            row.courier.clone_from(&details.courier);
        }
    }
}

/// What staff did to a table row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEvent {
    /// The row became the selected one: an arrow key, or a single click.
    Selected(usize),
    DoubleClicked(usize),
    /// Enter, with the table focused.
    Enter,
}

/// The row whose detail to open for `event`, among `shown` rows with
/// `selected` selected. Moving through the table only selects; opening takes
/// Enter or a double click.
pub fn row_to_open(event: RowEvent, selected: Option<usize>, shown: usize) -> Option<usize> {
    let row = match event {
        RowEvent::Selected(_) => None,
        RowEvent::DoubleClicked(row) => Some(row),
        RowEvent::Enter => selected,
    };
    row.filter(|&row| row < shown)
}

/// The table row of `key` among the `shown` rows (indexes into `rows`), for
/// selecting it again when the detail closes. `None` when a rescan or a
/// filter has taken it away.
pub fn row_of(rows: &[DeliveryRow], shown: &[usize], key: &DeliveryKey) -> Option<usize> {
    shown.iter().position(|&i| &rows[i].key == key)
}

/// The three parts of a detail page's breadcrumb: the archive's page name,
/// the Customer (or Supplier) and the date. The first leads back to the table.
pub fn breadcrumb_parts(archive: &str, name: &str, date: &str) -> [String; 3] {
    [archive.to_owned(), name.to_owned(), date.to_owned()]
}

/// Whether Esc leaves the detail page for the table. Esc first belongs to
/// whatever is open on top of the page (a dialog, a name being edited).
pub fn esc_goes_back(dialog_open: bool) -> bool {
    !dialog_open
}

/// Why the Deliveries table has no rows to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyKind {
    /// The scan failed: the folder is missing or not set.
    ScanFailed,
    /// The folder holds no Deliveries.
    NoDeliveries,
    /// The filters hide every Delivery.
    NoMatch,
}

/// The empty state to show instead of the table, if any. `total` rows were
/// scanned and `shown` pass the filters.
pub fn empty_kind(
    total: usize,
    shown: usize,
    scan_failed: bool,
    scanning: bool,
) -> Option<EmptyKind> {
    if shown > 0 {
        None
    } else if total > 0 {
        Some(EmptyKind::NoMatch)
    } else if scanning {
        None
    } else if scan_failed {
        Some(EmptyKind::ScanFailed)
    } else {
        Some(EmptyKind::NoDeliveries)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Customer,
    DeliveryDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

/// What staff asked the table to show: a sort, and filters on Customer name
/// and Delivery Date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// `None` keeps the scan order: by Customer, then Delivery Date.
    pub sort: Option<(SortColumn, SortOrder)>,
    /// Shows only Customers whose name contains this, ignoring case and
    /// surrounding spaces. Empty shows every Customer.
    pub customer: String,
    /// Earliest Delivery Date shown, inclusive.
    pub from: Option<Date>,
    /// Latest Delivery Date shown, inclusive.
    pub to: Option<Date>,
}

impl Default for Query {
    /// Newest Deliveries first, nothing filtered.
    fn default() -> Self {
        Self {
            sort: Some((SortColumn::DeliveryDate, SortOrder::Descending)),
            customer: String::new(),
            from: None,
            to: None,
        }
    }
}

/// Indices into `rows` of the rows `query` shows, in display order.
pub fn visible(rows: &[DeliveryRow], query: &Query) -> Vec<usize> {
    let needle = query.customer.trim().to_lowercase();
    let (from, to) = match (query.from, query.to) {
        (Some(from), Some(to)) if from > to => (Some(to), Some(from)),
        range => range,
    };
    let mut shown: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            let date = row.key.delivery_date;
            row.key.customer.to_lowercase().contains(&needle)
                && from.is_none_or(|from| date >= from)
                && to.is_none_or(|to| date <= to)
        })
        .map(|(i, _)| i)
        .collect();
    if let Some((column, order)) = query.sort {
        shown.sort_by(|&a, &b| {
            let (a, b) = (&rows[a].key, &rows[b].key);
            let ordering = match column {
                SortColumn::Customer => {
                    compare_customers(a, b).then(a.delivery_date.cmp(&b.delivery_date))
                }
                SortColumn::DeliveryDate => a
                    .delivery_date
                    .cmp(&b.delivery_date)
                    .then_with(|| compare_customers(a, b)),
            };
            match order {
                SortOrder::Ascending => ordering,
                SortOrder::Descending => ordering.reverse(),
            }
        });
    }
    shown
}

/// Alphabetical, ignoring case; names differing only in case keep a fixed order.
fn compare_customers(a: &DeliveryKey, b: &DeliveryKey) -> Ordering {
    a.customer
        .to_lowercase()
        .cmp(&b.customer.to_lowercase())
        .then_with(|| a.customer.cmp(&b.customer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use warehouse_delivery_proof::notice::keys;
    use warehouse_delivery_proof::upload_engine::DeliveryScan;

    fn delivery(customer: &str, day: i8, pending: usize, uploaded: usize) -> DeliveryScan {
        DeliveryScan {
            customer: customer.into(),
            delivery_date: date(2026, 12, day),
            pending_photos: (0..pending).map(|i| format!("p{i}.jpg").into()).collect(),
            uploaded_photos: (0..uploaded).map(|i| format!("u{i}.jpg").into()).collect(),
            customer_post_url: (uploaded > 0).then(|| format!("https://discord.test/{customer}")),
        }
    }

    fn scan(deliveries: Vec<DeliveryScan>) -> ProofFolderScan {
        ProofFolderScan {
            deliveries,
            unplaced_photos: Vec::new(),
            customer_names: Vec::new(),
            customer_name_warnings: Vec::new(),
            identity_warnings: Vec::new(),
            identity_candidates: Vec::new(),
            customer_name_warning_error: None,
        }
    }

    /// `rows` built from (customer, day) pairs, all uploaded.
    fn table(deliveries: &[(&str, i8)]) -> Vec<DeliveryRow> {
        rows(
            &scan(
                deliveries
                    .iter()
                    .map(|&(customer, day)| delivery(customer, day, 0, 1))
                    .collect(),
            ),
            None,
        )
    }

    fn shown(rows: &[DeliveryRow], query: &Query) -> Vec<(String, i8)> {
        visible(rows, query)
            .into_iter()
            .map(|i| {
                (
                    rows[i].key.customer.clone(),
                    rows[i].key.delivery_date.day(),
                )
            })
            .collect()
    }

    fn pairs(list: &[(&str, i8)]) -> Vec<(String, i8)> {
        list.iter().map(|&(c, d)| (c.to_owned(), d)).collect()
    }

    fn failure_at(customer: &str, day: i8) -> EngineError {
        // The only way to get an EngineError naming a Delivery is a failed pass,
        // so build one through the engine with the fake.
        use std::sync::Arc;
        use warehouse_delivery_proof::clock::FixedClock;
        use warehouse_delivery_proof::proof_forum::ProofForumError;
        use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;
        use warehouse_delivery_proof::upload_engine::UploadEngine;

        let proof_folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let folder = proof_folder
            .path()
            .join(customer)
            .join(date(2026, 12, day).to_string());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.jpg"), b"photo").unwrap();
        let forum = Arc::new(FakeProofForum::new());
        forum.fail_next_call(ProofForumError::Unavailable("offline".into()));
        UploadEngine::new(
            proof_folder.path(),
            forum,
            data.path().join("ledger.json"),
            Arc::new(FixedClock(date(2026, 12, 31))),
        )
        .upload_pass()
        .unwrap_err()
    }

    #[test]
    fn selecting_a_row_never_opens_it_but_enter_and_double_click_do() {
        // Arrow keys and a single click both arrive as a selection.
        assert_eq!(row_to_open(RowEvent::Selected(3), None, 10), None);
        assert_eq!(row_to_open(RowEvent::Selected(3), Some(3), 10), None);
        // A double click opens the row it landed on.
        assert_eq!(
            row_to_open(RowEvent::DoubleClicked(3), Some(3), 10),
            Some(3)
        );
        // Enter opens the selected row, and nothing without one.
        assert_eq!(row_to_open(RowEvent::Enter, Some(4), 10), Some(4));
        assert_eq!(row_to_open(RowEvent::Enter, None, 10), None);
        // A row that is no longer there is not opened.
        assert_eq!(row_to_open(RowEvent::Enter, Some(10), 10), None);
        assert_eq!(row_to_open(RowEvent::DoubleClicked(12), None, 10), None);
    }

    #[test]
    fn the_breadcrumb_runs_from_the_archive_to_the_name_to_the_date() {
        assert_eq!(
            breadcrumb_parts("Pengiriman", "Puskesmas Ubung", "17 Desember 2026"),
            ["Pengiriman", "Puskesmas Ubung", "17 Desember 2026"]
        );
    }

    #[test]
    fn esc_goes_back_unless_a_dialog_is_open() {
        assert!(esc_goes_back(false));
        assert!(!esc_goes_back(true));
    }

    #[test]
    fn returning_from_the_detail_finds_the_opened_delivery_where_it_is_now() {
        let rows = table(&[("Alfa", 1), ("Beta", 2), ("Gamma", 3)]);
        let beta = rows[1].key.clone();
        // The newest-first order shows Gamma, Beta, Alfa.
        let query = Query::default();
        assert_eq!(row_of(&rows, &visible(&rows, &query), &beta), Some(1));
        // A filter that hides the Delivery leaves nothing to select.
        let query = Query {
            customer: "alf".into(),
            ..Query::default()
        };
        assert_eq!(row_of(&rows, &visible(&rows, &query), &beta), None);
        // Rows that moved while the detail was open: found at the new place.
        let query = Query {
            sort: Some((SortColumn::Customer, SortOrder::Descending)),
            ..Query::default()
        };
        assert_eq!(row_of(&rows, &visible(&rows, &query), &beta), Some(1));
        assert_eq!(
            row_of(&rows, &visible(&rows, &query), &rows[0].key),
            Some(2)
        );
    }

    #[test]
    fn rows_show_the_names_set_on_their_delivery() {
        let mut rows = table(&[("Alfa", 1), ("Beta", 2)]);
        let details = HashMap::from([(
            rows[1].key.clone(),
            DeliveryDetails {
                responsible_staff: Some("Budi".into()),
                courier: None,
            },
        )]);
        add_details(&mut rows, &details);
        assert_eq!(rows[0].responsible_staff, None);
        assert_eq!(rows[1].responsible_staff.as_deref(), Some("Budi"));
        assert_eq!(rows[1].courier, None);
    }

    #[test]
    fn the_empty_table_says_why_it_is_empty() {
        // Rows shown: no empty state.
        assert_eq!(empty_kind(5, 2, false, false), None);
        // The first scan is still running: the status line says so.
        assert_eq!(empty_kind(0, 0, false, true), None);
        // The scan failed (no folder, no settings): fix it in Settings.
        assert_eq!(empty_kind(0, 0, true, false), Some(EmptyKind::ScanFailed));
        // A scan that found nothing.
        assert_eq!(
            empty_kind(0, 0, false, false),
            Some(EmptyKind::NoDeliveries)
        );
        // Rows exist but the filters hide them all.
        assert_eq!(empty_kind(5, 0, false, false), Some(EmptyKind::NoMatch));
        // A rescan over rows the filters hide still says so.
        assert_eq!(empty_kind(5, 0, false, true), Some(EmptyKind::NoMatch));
    }

    #[test]
    fn every_status_has_text_in_both_languages() {
        use crate::i18n::{Language, Translator};
        for language in Language::ALL {
            let t = Translator::new(language);
            for status in [
                DeliveryStatus::Uploaded,
                DeliveryStatus::Pending,
                DeliveryStatus::Error,
                DeliveryStatus::Empty,
            ] {
                assert_ne!(t.t(status.key()), status.key(), "{}", language.code());
            }
        }
    }

    #[test]
    fn rows_count_photos_and_derive_the_status() {
        let rows = rows(
            &scan(vec![
                delivery("Apotek Sehat", 1, 0, 3),
                delivery("Apotek Sehat", 2, 2, 1),
                delivery("Klinik Pratama", 3, 4, 0),
                delivery("RS Sanglah", 4, 0, 0),
            ]),
            None,
        );
        let summary: Vec<_> = rows
            .iter()
            .map(|r| (r.photo_count, r.pending_count, r.status))
            .collect();
        assert_eq!(
            summary,
            [
                (3, 0, DeliveryStatus::Uploaded),
                (3, 2, DeliveryStatus::Pending),
                (4, 4, DeliveryStatus::Pending),
                (0, 0, DeliveryStatus::Empty),
            ]
        );
        assert_eq!(
            rows[0].customer_post_url.as_deref(),
            Some("https://discord.test/Apotek Sehat")
        );
        assert_eq!(rows[2].customer_post_url, None, "never uploaded: no link");
    }

    #[test]
    fn the_delivery_a_failed_pass_stopped_at_shows_the_error() {
        let failure = failure_at("Klinik Pratama", 3);
        let rows = rows(
            &scan(vec![
                delivery("Apotek Sehat", 3, 1, 0),
                delivery("Klinik Pratama", 3, 1, 0),
                delivery("Klinik Pratama", 4, 1, 0),
            ]),
            Some(&failure),
        );
        let statuses: Vec<_> = rows.iter().map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [
                DeliveryStatus::Pending,
                DeliveryStatus::Error,
                DeliveryStatus::Pending
            ]
        );
        assert_eq!(
            rows[1].error.as_ref().map(|n| n.key),
            Some(keys::ERROR_DISCORD_UNAVAILABLE)
        );
        assert_eq!(rows[0].error, None);
    }

    #[test]
    fn an_error_clears_once_the_delivery_has_nothing_pending() {
        let failure = failure_at("Klinik Pratama", 3);
        let rows = rows(
            &scan(vec![delivery("Klinik Pratama", 3, 0, 2)]),
            Some(&failure),
        );
        assert_eq!(rows[0].status, DeliveryStatus::Uploaded);
        assert_eq!(rows[0].error, None);
    }

    #[test]
    fn default_order_is_newest_first() {
        let rows = table(&[("Apotek Sehat", 1), ("Apotek Sehat", 9), ("RS Sanglah", 5)]);
        assert_eq!(
            shown(&rows, &Query::default()),
            pairs(&[("Apotek Sehat", 9), ("RS Sanglah", 5), ("Apotek Sehat", 1)])
        );
    }

    #[test]
    fn sorts_by_customer_ignoring_case_then_by_date() {
        let rows = table(&[
            ("RS Sanglah", 5),
            ("apotek Kimia", 2),
            ("Apotek Sehat", 9),
            ("Apotek Sehat", 1),
        ]);
        let ascending = Query {
            sort: Some((SortColumn::Customer, SortOrder::Ascending)),
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &ascending),
            pairs(&[
                ("apotek Kimia", 2),
                ("Apotek Sehat", 1),
                ("Apotek Sehat", 9),
                ("RS Sanglah", 5),
            ])
        );
        let descending = Query {
            sort: Some((SortColumn::Customer, SortOrder::Descending)),
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &descending),
            pairs(&[
                ("RS Sanglah", 5),
                ("Apotek Sehat", 9),
                ("Apotek Sehat", 1),
                ("apotek Kimia", 2),
            ])
        );
    }

    #[test]
    fn sorts_by_delivery_date_then_by_customer() {
        let rows = table(&[("RS Sanglah", 5), ("Apotek Sehat", 5), ("Klinik", 1)]);
        let ascending = Query {
            sort: Some((SortColumn::DeliveryDate, SortOrder::Ascending)),
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &ascending),
            pairs(&[("Klinik", 1), ("Apotek Sehat", 5), ("RS Sanglah", 5)])
        );
    }

    #[test]
    fn no_sort_keeps_the_scan_order() {
        let rows = table(&[("B", 2), ("A", 1), ("C", 3)]);
        let unsorted = Query {
            sort: None,
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &unsorted),
            pairs(&[("B", 2), ("A", 1), ("C", 3)])
        );
    }

    #[test]
    fn filters_by_part_of_the_customer_name_ignoring_case() {
        let rows = table(&[
            ("Puskesmas Ubung", 1),
            ("Puskesmas Kuta", 2),
            ("RS Sanglah", 3),
        ]);
        let query = |text: &str| Query {
            customer: text.into(),
            sort: None,
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &query("  puskesmas ")),
            pairs(&[("Puskesmas Ubung", 1), ("Puskesmas Kuta", 2)])
        );
        assert_eq!(
            shown(&rows, &query("UBUNG")),
            pairs(&[("Puskesmas Ubung", 1)])
        );
        assert_eq!(shown(&rows, &query("")).len(), 3);
        assert!(shown(&rows, &query("Apotek")).is_empty());
    }

    #[test]
    fn filters_by_an_inclusive_date_range() {
        let rows = table(&[("A", 1), ("A", 5), ("A", 10), ("A", 20)]);
        let range = |from: Option<i8>, to: Option<i8>| Query {
            from: from.map(|d| date(2026, 12, d)),
            to: to.map(|d| date(2026, 12, d)),
            sort: None,
            ..Query::default()
        };
        assert_eq!(
            shown(&rows, &range(Some(5), Some(10))),
            pairs(&[("A", 5), ("A", 10)])
        );
        assert_eq!(
            shown(&rows, &range(Some(10), None)),
            pairs(&[("A", 10), ("A", 20)])
        );
        assert_eq!(
            shown(&rows, &range(None, Some(5))),
            pairs(&[("A", 1), ("A", 5)])
        );
        assert_eq!(
            shown(&rows, &range(Some(10), Some(5))),
            pairs(&[("A", 5), ("A", 10)]),
            "a reversed range is read the right way round"
        );
    }

    #[test]
    fn customer_and_date_filters_combine_with_a_sort() {
        let rows = table(&[
            ("Puskesmas Ubung", 1),
            ("Puskesmas Ubung", 8),
            ("Puskesmas Kuta", 7),
            ("RS Sanglah", 7),
        ]);
        let query = Query {
            sort: Some((SortColumn::DeliveryDate, SortOrder::Descending)),
            customer: "puskesmas".into(),
            from: Some(date(2026, 12, 5)),
            to: None,
        };
        assert_eq!(
            shown(&rows, &query),
            pairs(&[("Puskesmas Ubung", 8), ("Puskesmas Kuta", 7)])
        );
    }
}
