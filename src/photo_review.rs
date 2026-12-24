//! The Foto Masuk review's rules, with no GPUI: what each Photo Review Group's
//! row in the group list says, its status, and which group is selected as
//! staff move through the list, split, merge and move photos.
//! [`crate::photo_organizer_view`] draws them; the organizer operations
//! themselves live in [`warehouse_delivery_proof::photo_organizer`].

use std::collections::BTreeSet;

use jiff::civil::{Date, Time};
use warehouse_delivery_proof::photo_organizer::OrganizationSession;

/// A group's status `Tag` in the list and the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupStatus {
    /// Siap: it has a Customer and a Delivery Date, and no warning is open.
    Ready,
    /// Peringatan: photos with warnings still need their date confirmed.
    Warning,
    /// Belum lengkap: the Customer or the Delivery Date is missing.
    Incomplete,
}

impl GroupStatus {
    pub fn key(self) -> &'static str {
        match self {
            Self::Ready => "intake-status-ready",
            Self::Warning => "intake-status-warning",
            Self::Incomplete => "intake-status-incomplete",
        }
    }
}

/// What one row of the group list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    /// 1-based, as staff count groups.
    pub number: usize,
    /// Earliest and latest capture time of the group's photos.
    pub times: Option<(Time, Time)>,
    pub customer: Option<String>,
    pub date: Option<Date>,
    pub photos: usize,
    /// The group's own Responsible Staff, else the session's.
    pub staff: Option<String>,
    pub status: GroupStatus,
}

/// The status of group `index` of `session`.
pub fn group_status(session: &OrganizationSession, index: usize) -> GroupStatus {
    let Some(group) = session.groups.get(index) else {
        return GroupStatus::Incomplete;
    };
    if group.customer.is_none() || group.date.is_none() {
        GroupStatus::Incomplete
    } else if session.date_needs_review(index) {
        GroupStatus::Warning
    } else {
        GroupStatus::Ready
    }
}

/// The list row of group `index`; `None` for a group that doesn't exist.
pub fn group_row(session: &OrganizationSession, index: usize) -> Option<GroupRow> {
    let group = session.groups.get(index)?;
    let times = group
        .photos
        .iter()
        .filter_map(|photo| photo.timestamp.map(|t| t.time()))
        .fold(None, |range: Option<(Time, Time)>, time| match range {
            None => Some((time, time)),
            Some((first, last)) => Some((first.min(time), last.max(time))),
        });
    Some(GroupRow {
        number: index + 1,
        times,
        customer: group.customer.clone(),
        date: group.date,
        photos: group.photos.len(),
        staff: group
            .staff_override
            .clone()
            .or_else(|| session.session_staff.clone()),
        status: group_status(session, index),
    })
}

/// Every group's row, in list order.
pub fn group_rows(session: &OrganizationSession) -> Vec<GroupRow> {
    (0..session.groups.len())
        .filter_map(|index| group_row(session, index))
        .collect()
}

/// A capture time as Indonesian clocks write it: `09.10`.
pub fn clock(time: Time) -> String {
    format!("{:02}.{:02}", time.hour(), time.minute())
}

/// A row's time range, `09.10–09.36`, or one time when they are the same.
pub fn time_range(times: (Time, Time)) -> String {
    let (first, last) = (clock(times.0), clock(times.1));
    if first == last {
        first
    } else {
        format!("{first}–{last}")
    }
}

/// The group selected when the review opens: the first that isn't ready,
/// else the first.
pub fn initial_selection(statuses: &[GroupStatus]) -> usize {
    statuses
        .iter()
        .position(|status| *status != GroupStatus::Ready)
        .unwrap_or(0)
}

/// The arrow keys: one group up (`-1`) or down (`1`), staying in the list.
pub fn step_selection(selected: usize, groups: usize, delta: isize) -> usize {
    if groups == 0 {
        return 0;
    }
    selected.saturating_add_signed(delta).min(groups - 1)
}

/// A selection kept inside a list that may have shrunk.
pub fn clamp_selection(selected: usize, groups: usize) -> usize {
    selected.min(groups.saturating_sub(1))
}

/// Where "Pisahkan di sini" splits the group: at the first picked photo,
/// which starts the new group. `None` when nothing or only the first photo
/// is picked, which would leave the group empty.
pub fn split_point(picked: &BTreeSet<usize>) -> Option<usize> {
    picked.first().copied().filter(|at| *at > 0)
}

/// After a split of group `group`, its new second half is selected: it is
/// the group that needs a Customer next.
pub fn selection_after_split(group: usize) -> usize {
    group + 1
}

/// After group `group` is merged with the next one, the merged group stays
/// selected.
pub fn selection_after_merge(group: usize) -> usize {
    group
}

/// The `move_photo` calls that move the picked photos of group `from` to
/// group `to`, as `(from, photo, to)`, in their order in the group so they
/// arrive in that order: each index allows for the photos moved before it.
pub fn move_plan(picked: &BTreeSet<usize>, from: usize, to: usize) -> Vec<(usize, usize, usize)> {
    picked
        .iter()
        .enumerate()
        .map(|(moved, photo)| (from, photo - moved, to))
        .collect()
}

/// The `hold_photo` calls that hold the picked photos of `group`, highest first.
pub fn hold_plan(picked: &BTreeSet<usize>, group: usize) -> Vec<(usize, usize)> {
    picked.iter().rev().map(|photo| (group, *photo)).collect()
}

/// After photos moved from `from` to `to`, the group they went to is
/// selected. When the move emptied `from`, the organizer removed it, and a
/// target after it moved up by one.
pub fn selection_after_move(from: usize, to: usize, emptied: bool) -> usize {
    if emptied && from < to { to - 1 } else { to }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jiff::civil::{date, time};
    use warehouse_delivery_proof::photo_organizer::{
        IntakeReview, PhotoReviewGroup, PhotoWarning, ReviewPhoto,
    };

    use super::*;

    fn photo(name: &str, at: Option<Time>, warned: bool) -> ReviewPhoto {
        ReviewPhoto {
            path: PathBuf::from(name),
            timestamp: at.map(|t| date(2026, 12, 17).to_datetime(t)),
            exif_timestamp: None,
            warnings: if warned {
                vec![PhotoWarning::MetadataConflict]
            } else {
                vec![]
            },
            gps: None,
        }
    }

    /// Three groups: a ready one, one with a warned photo, one without a date.
    fn session() -> OrganizationSession {
        let day = Some(date(2026, 12, 17));
        let review = IntakeReview {
            photos: vec![],
            groups: vec![
                PhotoReviewGroup {
                    date: day,
                    photos: vec![
                        photo("a1.jpg", Some(time(9, 36, 0, 0)), false),
                        photo("a2.jpg", Some(time(9, 10, 0, 0)), false),
                    ],
                },
                PhotoReviewGroup {
                    date: day,
                    photos: vec![photo("b1.jpg", Some(time(11, 40, 0, 0)), true)],
                },
                PhotoReviewGroup {
                    date: None,
                    photos: vec![photo("c1.jpg", None, false)],
                },
            ],
            duplicates: vec![],
        };
        let mut session =
            OrganizationSession::new(review, vec!["Puskesmas Ubung Kaja".into(), "RSUD".into()]);
        session.select_customer(0, "Puskesmas Ubung Kaja").unwrap();
        session.select_customer(1, "RSUD").unwrap();
        session.select_customer(2, "RSUD").unwrap();
        session
    }

    #[test]
    fn a_row_sums_up_its_group() {
        let mut session = session();
        session.set_session_staff(Some("Budi Santoso".into()));
        session
            .set_staff_override(1, Some("Ni Luh Sari".into()))
            .unwrap();
        let rows = group_rows(&session);
        assert_eq!(
            rows[0],
            GroupRow {
                number: 1,
                times: Some((time(9, 10, 0, 0), time(9, 36, 0, 0))),
                customer: Some("Puskesmas Ubung Kaja".into()),
                date: Some(date(2026, 12, 17)),
                photos: 2,
                staff: Some("Budi Santoso".into()),
                status: GroupStatus::Ready,
            }
        );
        assert_eq!(rows[1].staff.as_deref(), Some("Ni Luh Sari"));
        assert_eq!(rows[2].times, None);
        assert_eq!(rows[2].date, None);
        assert!(group_row(&session, 3).is_none());
    }

    #[test]
    fn status_is_ready_warning_or_incomplete() {
        let mut session = session();
        assert_eq!(
            group_rows(&session)
                .iter()
                .map(|row| row.status)
                .collect::<Vec<_>>(),
            [
                GroupStatus::Ready,
                GroupStatus::Warning,
                GroupStatus::Incomplete
            ]
        );
        session.confirm_date(1, date(2026, 12, 17)).unwrap();
        assert_eq!(group_status(&session, 1), GroupStatus::Ready);
        session.confirm_date(2, date(2026, 12, 17)).unwrap();
        assert_eq!(group_status(&session, 2), GroupStatus::Ready);
    }

    #[test]
    fn a_group_without_a_customer_is_incomplete_even_with_a_warning() {
        let review = IntakeReview {
            photos: vec![],
            groups: vec![PhotoReviewGroup {
                date: Some(date(2026, 12, 17)),
                photos: vec![photo("x.jpg", None, true)],
            }],
            duplicates: vec![],
        };
        let session = OrganizationSession::new(review, vec![]);
        assert_eq!(group_status(&session, 0), GroupStatus::Incomplete);
        assert_eq!(group_row(&session, 0).unwrap().customer, None);
    }

    #[test]
    fn time_ranges_use_indonesian_clocks() {
        assert_eq!(clock(time(9, 5, 0, 0)), "09.05");
        assert_eq!(
            time_range((time(9, 10, 0, 0), time(9, 36, 59, 0))),
            "09.10–09.36"
        );
        assert_eq!(time_range((time(14, 0, 0, 0), time(14, 0, 30, 0))), "14.00");
    }

    #[test]
    fn the_first_group_that_isnt_ready_is_selected_on_open() {
        use GroupStatus::*;
        assert_eq!(initial_selection(&[Ready, Warning, Incomplete]), 1);
        assert_eq!(initial_selection(&[Ready, Ready, Incomplete]), 2);
        assert_eq!(initial_selection(&[Ready, Ready]), 0);
        assert_eq!(initial_selection(&[]), 0);
        let statuses: Vec<_> = (0..3).map(|i| group_status(&session(), i)).collect();
        assert_eq!(initial_selection(&statuses), 1);
    }

    #[test]
    fn arrows_move_one_group_and_stop_at_the_ends() {
        assert_eq!(step_selection(0, 3, 1), 1);
        assert_eq!(step_selection(2, 3, 1), 2);
        assert_eq!(step_selection(1, 3, -1), 0);
        assert_eq!(step_selection(0, 3, -1), 0);
        assert_eq!(step_selection(0, 0, 1), 0);
        assert_eq!(clamp_selection(4, 2), 1);
        assert_eq!(clamp_selection(0, 0), 0);
    }

    #[test]
    fn a_split_selects_the_new_group_and_needs_a_photo_after_the_first() {
        let mut session = session();
        assert_eq!(split_point(&BTreeSet::new()), None);
        assert_eq!(split_point(&BTreeSet::from([0, 1])), None);
        let at = split_point(&BTreeSet::from([1])).unwrap();
        session.split(0, at).unwrap();
        let selected = selection_after_split(0);
        assert_eq!(session.groups.len(), 4);
        assert_eq!(
            session.groups[selected].photos[0].path,
            PathBuf::from("a2.jpg")
        );
    }

    #[test]
    fn a_merge_keeps_the_merged_group_selected() {
        let mut session = session();
        session.merge(1).unwrap();
        let selected = selection_after_merge(1);
        let names: Vec<_> = session.groups[selected]
            .photos
            .iter()
            .map(|p| p.path.clone())
            .collect();
        assert_eq!(names, [PathBuf::from("b1.jpg"), PathBuf::from("c1.jpg")]);
    }

    #[test]
    fn moving_picked_photos_selects_where_they_went() {
        let mut session = session();
        let picked = BTreeSet::from([0, 1]);
        let plan = move_plan(&picked, 0, 2);
        assert_eq!(plan, [(0, 0, 2), (0, 0, 2)]);
        assert_eq!(
            move_plan(&BTreeSet::from([1, 3, 4]), 2, 0),
            [(2, 1, 0), (2, 2, 0), (2, 2, 0)]
        );
        for (from, photo, to) in plan {
            session.move_photo(from, photo, to).unwrap();
        }
        // Group 0 was emptied and removed: the target moved up.
        let selected = selection_after_move(0, 2, true);
        assert_eq!(session.groups.len(), 2);
        let names: Vec<_> = session.groups[selected]
            .photos
            .iter()
            .map(|p| p.path.clone())
            .collect();
        assert_eq!(
            names,
            [
                PathBuf::from("c1.jpg"),
                PathBuf::from("a1.jpg"),
                PathBuf::from("a2.jpg")
            ]
        );
        assert_eq!(selection_after_move(2, 0, true), 0);
        assert_eq!(selection_after_move(0, 2, false), 2);
    }

    #[test]
    fn holding_picked_photos_goes_highest_first() {
        let mut session = session();
        let plan = hold_plan(&BTreeSet::from([0, 1]), 0);
        assert_eq!(plan, [(0, 1), (0, 0)]);
        for (group, photo) in plan {
            session.hold_photo(group, photo).unwrap();
        }
        assert_eq!(session.held.len(), 2);
        assert_eq!(clamp_selection(0, session.groups.len()), 0);
    }
}
