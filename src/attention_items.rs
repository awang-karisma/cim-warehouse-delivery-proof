//! The Attention Items of both archives and Photo Intake, grouped for the
//! Perlu Perhatian page, with the choices staff have for each. Plain data and
//! functions: the page (`crate::attention_view`) only renders them, and a
//! choice is carried out by the same `UploadEngine` operation the archive
//! pages used.

use std::path::{Path, PathBuf};

use warehouse_delivery_proof::photo_organizer::HoldReason;
use warehouse_delivery_proof::proof_forum::CustomerPost;
use warehouse_delivery_proof::upload_engine::{
    CustomerNameWarning, EngineError, IdentityProblem, IdentityWarning, UnplacedPhoto, UploadEngine,
};

use crate::shell::UploadKind;

/// What one archive last reported: its identity and similar-name warnings,
/// the posts a folder can be linked to, its folders and Unplaced Photos.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ArchiveAttention {
    pub identity: Vec<IdentityWarning>,
    pub similar: Vec<CustomerNameWarning>,
    pub candidates: Vec<CustomerPost>,
    pub folders: Vec<String>,
    pub unplaced: Vec<UnplacedPhoto>,
    /// The last identity check could not finish (e.g. Discord unreachable).
    pub check_failed: bool,
}

/// A held photo waiting for staff: moved aside by the organizer, or held in
/// the open Organization Session's draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HeldItem {
    pub path: PathBuf,
    pub reason: HoldReason,
    /// In the Holding Folder, so the Held Photos review can take it.
    pub moved: bool,
    /// Held in the open session's draft, not yet moved.
    pub draft: bool,
}

/// The kinds of Attention Item, in the order the page shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Identity,
    Similar,
    Held,
    Unplaced,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Identity, Self::Similar, Self::Held, Self::Unplaced];

    /// The catalog key of the group's heading.
    pub fn heading_key(self) -> &'static str {
        match self {
            Self::Identity => "attention-group-identity",
            Self::Similar => "attention-group-similar",
            Self::Held => "attention-group-held",
            Self::Unplaced => "attention-group-unplaced",
        }
    }
}

/// One thing staff can decide about an identity or similar-name item, carried
/// out by one `UploadEngine` operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Retitle the Discord post to the folder's new name.
    UpdateDiscord {
        folder: String,
    },
    /// Keep the Discord post's old title.
    KeepDiscordName {
        folder: String,
    },
    RestoreMarker {
        folder: String,
    },
    /// Link the folder to an existing post.
    LinkPost {
        folder: String,
        post: CustomerPost,
    },
    /// A linked folder is gone: keep its upload history without a folder.
    KeepHistory {
        historical: String,
    },
    /// A linked folder is gone: give its history to another folder and post.
    LinkHistory {
        historical: String,
        folder: String,
        post: CustomerPost,
    },
    /// A similar name is the same Customer: link it to that post.
    LinkSimilar {
        folder: String,
        post: CustomerPost,
    },
    /// A similar name is a new Customer.
    CreateNew {
        folder: String,
    },
}

impl Resolution {
    /// Carries the decision out in `engine`'s archive. Blocking: run it off
    /// the UI thread.
    pub fn apply(&self, engine: &UploadEngine) -> Result<(), EngineError> {
        match self {
            Self::UpdateDiscord { folder } => engine.decide_customer_rename(folder, true),
            Self::KeepDiscordName { folder } => engine.decide_customer_rename(folder, false),
            Self::RestoreMarker { folder } => engine.restore_customer_marker(folder),
            Self::LinkPost { folder, post } => engine.resolve_customer_identity(folder, &post.id),
            Self::KeepHistory { historical } => engine.acknowledge_missing_customer(historical),
            Self::LinkHistory {
                historical,
                folder,
                post,
            } => engine.resolve_historical_identity(historical, folder, &post.id),
            Self::LinkSimilar { folder, post } => {
                engine.decide_similar_customer(folder, Some(&post.id))
            }
            Self::CreateNew { folder } => engine.decide_similar_customer(folder, None),
        }
    }
}

/// One Attention Item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Identity {
        archive: UploadKind,
        warning: IdentityWarning,
        choices: Vec<Resolution>,
    },
    Similar {
        archive: UploadKind,
        warning: CustomerNameWarning,
        choices: Vec<Resolution>,
    },
    Held(HeldItem),
    Unplaced {
        archive: UploadKind,
        photo: UnplacedPhoto,
    },
}

impl Item {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Identity { .. } => Kind::Identity,
            Self::Similar { .. } => Kind::Similar,
            Self::Held(_) => Kind::Held,
            Self::Unplaced { .. } => Kind::Unplaced,
        }
    }

    /// The archive it belongs to; `None` for a held photo, which belongs to
    /// Photo Intake.
    pub fn archive(&self) -> Option<UploadKind> {
        match self {
            Self::Identity { archive, .. }
            | Self::Similar { archive, .. }
            | Self::Unplaced { archive, .. } => Some(*archive),
            Self::Held(_) => None,
        }
    }

    /// The folder it is about: the Customer or Supplier folder's name, or the
    /// folder a photo is in.
    pub fn folder(&self) -> String {
        match self {
            Self::Identity { warning, .. } => warning.customer.clone(),
            Self::Similar { warning, .. } => warning.customer.clone(),
            Self::Held(held) => parent(&held.path),
            Self::Unplaced { photo, .. } => parent(&photo.path),
        }
    }

    /// The choices staff have, offered as one control.
    pub fn choices(&self) -> &[Resolution] {
        match self {
            Self::Identity { choices, .. } | Self::Similar { choices, .. } => choices,
            Self::Held(_) | Self::Unplaced { .. } => &[],
        }
    }

    /// A rename whose Discord name staff already kept is settled: it stays
    /// listed, so the mismatch can still be fixed, but isn't counted.
    pub fn counted(&self) -> bool {
        !matches!(
            self,
            Self::Identity {
                warning: IdentityWarning {
                    problem: IdentityProblem::Renamed { kept: true, .. },
                    ..
                },
                ..
            }
        )
    }

    /// Identifies the item across refreshes, for the page's selections.
    pub fn key(&self) -> String {
        let archive = |kind: &UploadKind| match kind {
            UploadKind::Customer => "customer",
            UploadKind::Supplier => "supplier",
        };
        match self {
            Self::Identity {
                archive: kind,
                warning,
                ..
            } => format!(
                "identity/{}/{}/{:?}",
                archive(kind),
                warning.customer,
                warning.problem
            ),
            Self::Similar {
                archive: kind,
                warning,
                ..
            } => format!(
                "similar/{}/{}/{}",
                archive(kind),
                warning.customer,
                warning.existing_title
            ),
            Self::Held(held) => format!("held/{}", held.path.display()),
            Self::Unplaced {
                archive: kind,
                photo,
            } => format!("unplaced/{}/{}", archive(kind), photo.path.display()),
        }
    }
}

fn parent(path: &Path) -> String {
    path.parent().unwrap_or(path).to_string_lossy().into_owned()
}

/// One kind's items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    pub kind: Kind,
    pub items: Vec<Item>,
}

/// Every Attention Item, grouped by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Collected {
    /// Only kinds with items, in [`Kind::ALL`] order.
    pub groups: Vec<Group>,
    /// Per archive, indexed by [`UploadKind::index`].
    pub check_failed: [bool; 2],
}

impl Collected {
    /// The Perlu Perhatian count: every item staff must resolve, plus one
    /// per archive whose check failed, so the count never hides a problem
    /// the tray already reports.
    pub fn total(&self) -> usize {
        self.groups
            .iter()
            .flat_map(|group| &group.items)
            .filter(|item| item.counted())
            .count()
            + self.check_failed.iter().filter(|failed| **failed).count()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && !self.check_failed.contains(&true)
    }
}

/// Collects the Attention Items of both archives (indexed by
/// [`UploadKind::index`]) and Photo Intake's held photos, grouped by kind.
pub(crate) fn collect(archives: &[ArchiveAttention; 2], held: &[HeldItem]) -> Collected {
    let mut items: Vec<Item> = Vec::new();
    for kind in UploadKind::ALL {
        let archive = &archives[kind.index()];
        items.extend(archive.identity.iter().map(|warning| Item::Identity {
            archive: kind,
            warning: warning.clone(),
            choices: identity_choices(warning, archive),
        }));
        items.extend(archive.similar.iter().map(|warning| Item::Similar {
            archive: kind,
            warning: warning.clone(),
            choices: similar_choices(warning, &archive.candidates),
        }));
        items.extend(archive.unplaced.iter().map(|photo| Item::Unplaced {
            archive: kind,
            photo: photo.clone(),
        }));
    }
    items.extend(held.iter().cloned().map(Item::Held));
    let groups = Kind::ALL
        .into_iter()
        .filter_map(|kind| {
            let items: Vec<_> = items
                .iter()
                .filter(|item| item.kind() == kind)
                .cloned()
                .collect();
            (!items.is_empty()).then_some(Group { kind, items })
        })
        .collect();
    Collected {
        groups,
        check_failed: archives.each_ref().map(|archive| archive.check_failed),
    }
}

/// The same choices the archive pages offered as buttons, problem by problem.
fn identity_choices(warning: &IdentityWarning, archive: &ArchiveAttention) -> Vec<Resolution> {
    let folder = || warning.customer.clone();
    let mut choices = Vec::new();
    if let IdentityProblem::Renamed { kept, .. } = &warning.problem {
        choices.push(Resolution::UpdateDiscord { folder: folder() });
        if !kept {
            choices.push(Resolution::KeepDiscordName { folder: folder() });
        }
    }
    if warning.can_restore {
        choices.push(Resolution::RestoreMarker { folder: folder() });
    }
    if matches!(
        warning.problem,
        IdentityProblem::AmbiguousHistory
            | IdentityProblem::UnresolvedCustomer
            | IdentityProblem::UnknownPost
    ) {
        choices.extend(archive.candidates.iter().map(|post| Resolution::LinkPost {
            folder: folder(),
            post: post.clone(),
        }));
    }
    if warning.problem == IdentityProblem::MissingFolder {
        choices.push(Resolution::KeepHistory {
            historical: folder(),
        });
        for target in &archive.folders {
            choices.extend(
                archive
                    .candidates
                    .iter()
                    .map(|post| Resolution::LinkHistory {
                        historical: folder(),
                        folder: target.clone(),
                        post: post.clone(),
                    }),
            );
        }
    }
    choices
}

fn similar_choices(warning: &CustomerNameWarning, candidates: &[CustomerPost]) -> Vec<Resolution> {
    candidates
        .iter()
        .filter(|post| post.title == warning.existing_title)
        .map(|post| Resolution::LinkSimilar {
            folder: warning.customer.clone(),
            post: post.clone(),
        })
        .chain([Resolution::CreateNew {
            folder: warning.customer.clone(),
        }])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use warehouse_delivery_proof::proof_forum::CustomerPostId;
    use warehouse_delivery_proof::upload_engine::UnplacedReason;

    fn post(id: &str, title: &str) -> CustomerPost {
        CustomerPost {
            id: CustomerPostId(id.into()),
            title: title.into(),
            archived: false,
        }
    }

    fn warning(folder: &str, problem: IdentityProblem, can_restore: bool) -> IdentityWarning {
        IdentityWarning {
            customer: folder.into(),
            problem,
            can_restore,
        }
    }

    fn unplaced(path: &str) -> UnplacedPhoto {
        UnplacedPhoto {
            path: path.into(),
            reason: UnplacedReason::Root,
        }
    }

    fn held(path: &str) -> HeldItem {
        HeldItem {
            path: path.into(),
            reason: HoldReason::MissingDate,
            moved: true,
            draft: false,
        }
    }

    #[test]
    fn both_archives_and_photo_intake_are_grouped_by_kind_in_page_order() {
        let customer = ArchiveAttention {
            identity: vec![warning("Toko A", IdentityProblem::MissingMarker, true)],
            similar: vec![CustomerNameWarning {
                customer: "toko b".into(),
                existing_title: "Toko B".into(),
            }],
            unplaced: vec![unplaced("/proof/loose.jpg")],
            ..Default::default()
        };
        let supplier = ArchiveAttention {
            identity: vec![warning("CV Maju", IdentityProblem::AlteredMarker, true)],
            unplaced: vec![unplaced("/supplier/CV Maju/loose.jpg")],
            ..Default::default()
        };
        let collected = collect(&[customer, supplier], &[held("/holding/a.jpg")]);

        let kinds: Vec<_> = collected.groups.iter().map(|group| group.kind).collect();
        assert_eq!(kinds, Kind::ALL);
        let described: Vec<Vec<(Option<UploadKind>, String)>> = collected
            .groups
            .iter()
            .map(|group| {
                group
                    .items
                    .iter()
                    .map(|item| (item.archive(), item.folder()))
                    .collect()
            })
            .collect();
        assert_eq!(
            described,
            [
                vec![
                    (Some(UploadKind::Customer), "Toko A".to_owned()),
                    (Some(UploadKind::Supplier), "CV Maju".to_owned()),
                ],
                vec![(Some(UploadKind::Customer), "toko b".to_owned())],
                vec![(None, "/holding".to_owned())],
                vec![
                    (Some(UploadKind::Customer), "/proof".to_owned()),
                    (Some(UploadKind::Supplier), "/supplier/CV Maju".to_owned()),
                ],
            ]
        );
        assert_eq!(collected.total(), 6);
    }

    #[test]
    fn kinds_without_items_are_left_out_and_nothing_waiting_counts_zero() {
        let collected = collect(&Default::default(), &[]);
        assert!(collected.groups.is_empty());
        assert!(collected.is_empty());
        assert_eq!(collected.total(), 0);

        let only_held = collect(&Default::default(), &[held("/holding/a.jpg")]);
        assert_eq!(only_held.groups.len(), 1);
        assert_eq!(only_held.groups[0].kind, Kind::Held);
        assert_eq!(only_held.total(), 1);
    }

    #[test]
    fn a_kept_rename_stays_listed_but_is_not_counted_while_a_failed_check_is() {
        let customer = ArchiveAttention {
            identity: vec![
                warning(
                    "Toko Baru",
                    IdentityProblem::Renamed {
                        old_name: "Toko Lama".into(),
                        kept: true,
                    },
                    false,
                ),
                warning("Toko A", IdentityProblem::MissingMarker, true),
            ],
            ..Default::default()
        };
        let supplier = ArchiveAttention {
            check_failed: true,
            ..Default::default()
        };
        let collected = collect(&[customer, supplier], &[]);
        assert_eq!(collected.groups[0].items.len(), 2);
        assert!(!collected.groups[0].items[0].counted());
        assert_eq!(collected.check_failed, [false, true]);
        assert_eq!(
            collected.total(),
            2,
            "one missing marker and one failed check"
        );
        assert!(!collected.is_empty());
        assert!(
            !collect(
                &[
                    Default::default(),
                    ArchiveAttention {
                        check_failed: true,
                        ..Default::default()
                    }
                ],
                &[]
            )
            .is_empty()
        );
    }

    #[test]
    fn each_problem_offers_the_choices_the_archive_page_offered() {
        let candidates = vec![post("1", "Toko A"), post("2", "Toko B")];
        let archive = ArchiveAttention {
            candidates: candidates.clone(),
            folders: vec!["Toko A".into(), "Toko C".into()],
            ..Default::default()
        };
        let folder = |name: &str| name.to_owned();
        let renamed = |kept| IdentityProblem::Renamed {
            old_name: "Toko Lama".into(),
            kept,
        };

        assert_eq!(
            identity_choices(&warning("Toko A", renamed(false), false), &archive),
            [
                Resolution::UpdateDiscord {
                    folder: folder("Toko A")
                },
                Resolution::KeepDiscordName {
                    folder: folder("Toko A")
                },
            ]
        );
        assert_eq!(
            identity_choices(&warning("Toko A", renamed(true), false), &archive),
            [Resolution::UpdateDiscord {
                folder: folder("Toko A")
            }]
        );
        assert_eq!(
            identity_choices(
                &warning("Toko A", IdentityProblem::MissingMarker, true),
                &archive
            ),
            [Resolution::RestoreMarker {
                folder: folder("Toko A")
            }]
        );
        assert!(
            identity_choices(
                &warning("Toko A", IdentityProblem::DuplicatePost, false),
                &archive
            )
            .is_empty(),
            "a copied marker is fixed by removing the copy by hand"
        );
        for problem in [
            IdentityProblem::UnknownPost,
            IdentityProblem::AmbiguousHistory,
            IdentityProblem::UnresolvedCustomer,
        ] {
            assert_eq!(
                identity_choices(&warning("Toko C", problem, false), &archive),
                candidates
                    .iter()
                    .map(|post| Resolution::LinkPost {
                        folder: folder("Toko C"),
                        post: post.clone(),
                    })
                    .collect::<Vec<_>>()
            );
        }
        let missing = identity_choices(
            &warning("Toko Hilang", IdentityProblem::MissingFolder, false),
            &archive,
        );
        assert_eq!(missing.len(), 1 + 2 * 2, "keep history, or folder × post");
        assert_eq!(
            missing[0],
            Resolution::KeepHistory {
                historical: folder("Toko Hilang")
            }
        );
        assert_eq!(
            missing[4],
            Resolution::LinkHistory {
                historical: folder("Toko Hilang"),
                folder: folder("Toko C"),
                post: post("2", "Toko B"),
            }
        );
    }

    #[test]
    fn a_similar_name_links_only_to_posts_with_that_title_or_creates_a_new_customer() {
        let similar = CustomerNameWarning {
            customer: "toko a".into(),
            existing_title: "Toko A".into(),
        };
        assert_eq!(
            similar_choices(&similar, &[post("1", "Toko A"), post("2", "Toko B")]),
            [
                Resolution::LinkSimilar {
                    folder: "toko a".into(),
                    post: post("1", "Toko A"),
                },
                Resolution::CreateNew {
                    folder: "toko a".into()
                },
            ]
        );
    }

    #[test]
    fn keys_tell_items_apart_across_archives() {
        let same = ArchiveAttention {
            identity: vec![warning("Toko A", IdentityProblem::MissingMarker, true)],
            ..Default::default()
        };
        let collected = collect(&[same.clone(), same], &[]);
        let items = &collected.groups[0].items;
        assert_ne!(items[0].key(), items[1].key());
    }

    /// A choice runs the engine operation, and the item is gone from the
    /// next check.
    #[test]
    fn restoring_a_marker_resolves_the_item() {
        use std::sync::Arc;
        use warehouse_delivery_proof::clock::FixedClock;
        use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;

        let temp = tempfile::tempdir().unwrap();
        let proof = temp.path().join("proof");
        let delivery = proof.join("Toko A/2026-12-17");
        std::fs::create_dir_all(&delivery).unwrap();
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/red-8x6.jpg"),
            delivery.join("a.jpg"),
        )
        .unwrap();
        let engine = UploadEngine::new(
            &proof,
            Arc::new(FakeProofForum::new()),
            temp.path().join("ledger.sqlite3"),
            Arc::new(FixedClock(jiff::civil::date(2026, 12, 18))),
        );
        engine.upload_pass().unwrap();
        std::fs::remove_file(proof.join("Toko A/.metadata")).unwrap();

        let attention = |engine: &UploadEngine| {
            let scan = engine.scan_identity_attention().unwrap();
            let archive = ArchiveAttention {
                identity: scan.identity_warnings,
                similar: scan.customer_name_warnings,
                candidates: scan.identity_candidates,
                ..Default::default()
            };
            collect(&[archive, Default::default()], &[])
        };
        let before = attention(&engine);
        assert_eq!(before.total(), 1);
        let item = &before.groups[0].items[0];
        assert_eq!(
            item.choices(),
            [Resolution::RestoreMarker {
                folder: "Toko A".into()
            }]
        );
        item.choices()[0].apply(&engine).unwrap();
        assert_eq!(attention(&engine), Collected::default());
    }
}
