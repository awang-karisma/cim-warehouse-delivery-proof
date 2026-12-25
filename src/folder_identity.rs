//! Local links between Customer (or Supplier) folders and their Discord
//! posts, and the folders' accidental-edit markers (`.metadata`). Customer
//! and Supplier identities follow the same rules in separate tables, chosen
//! by [`UploadNamespace`], so they never share a link, a rename decision or a
//! dismissed history.
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::upload_ledger::UploadNamespace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityProblem {
    MissingMarker,
    AlteredMarker,
    DuplicatePost,
    UnknownPost,
    AmbiguousHistory,
    UnresolvedCustomer,
    MissingFolder,
    Renamed { old_name: String, kept: bool },
}

/// An identity notice for one folder. `customer` names the Customer, or the
/// Supplier for the Supplier engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityWarning {
    pub customer: String,
    pub problem: IdentityProblem,
    pub can_restore: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    version: u32,
    post_id: String,
    folder_name: String,
    integrity: String,
}

impl Marker {
    fn new(post_id: &str, folder_name: &str) -> Self {
        let integrity = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&(1_u32, post_id, folder_name))
                    .expect("marker fields serialize"),
            )
        );
        Self {
            version: 1,
            post_id: post_id.to_owned(),
            folder_name: folder_name.to_owned(),
            integrity,
        }
    }

    fn valid(&self) -> bool {
        self.version == 1 && self.integrity == Self::new(&self.post_id, &self.folder_name).integrity
    }
}

/// The tables holding one archive's identity.
struct Tables {
    /// Folder ↔ post links: `customer_links` or `supplier_links`.
    links: &'static str,
    /// Missing folders staff chose to keep only as history.
    dismissed: &'static str,
    dismissed_column: &'static str,
    /// Name → post: `customer_posts` or `supplier_posts`.
    posts: &'static str,
    posts_column: &'static str,
    /// The `uploaded_photos.namespace` value.
    namespace: &'static str,
}

fn tables(namespace: UploadNamespace) -> Tables {
    match namespace {
        UploadNamespace::Customer => Tables {
            links: "customer_links",
            dismissed: "dismissed_customer_history",
            dismissed_column: "customer",
            posts: "customer_posts",
            posts_column: "customer",
            namespace: "customer",
        },
        UploadNamespace::Supplier => Tables {
            links: "supplier_links",
            dismissed: "dismissed_supplier_history",
            dismissed_column: "supplier",
            posts: "supplier_posts",
            posts_column: "supplier",
            namespace: "supplier",
        },
    }
}

/// A linked Customer folder renamed outside the app: its Deliveries'
/// Responsible Staff and Courier follow it to the new name. A name already
/// set under the new name for the same date is kept.
fn move_delivery_details(db: &Connection, old: &str, new: &str) -> io::Result<()> {
    for table in ["delivery_staff", "delivery_couriers"] {
        db.execute(
            &format!("UPDATE OR IGNORE {table} SET customer = ?2 WHERE customer = ?1"),
            (old, new),
        )
        .map_err(sql)?;
        db.execute(&format!("DELETE FROM {table} WHERE customer = ?1"), [old])
            .map_err(sql)?;
    }
    Ok(())
}

fn sql(error: rusqlite::Error) -> io::Error {
    io::Error::other(error)
}

fn write_marker(root: &Path, name: &str, post: &str, replace: bool) -> io::Result<()> {
    write_marker_named(root, name, post, name, replace)
}

fn write_marker_named(
    root: &Path,
    name: &str,
    post: &str,
    marker_name: &str,
    replace: bool,
) -> io::Result<()> {
    let path = root.join(name).join(".metadata");
    let data =
        serde_json::to_vec_pretty(&Marker::new(post, marker_name)).map_err(io::Error::other)?;
    let mut options = OpenOptions::new();
    options.write(true);
    if replace {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(path)?;
    file.write_all(&data)?;
    file.sync_all()
}

struct Link {
    post: String,
    name: String,
    written: bool,
    acknowledged: bool,
    kept_discord_name: Option<String>,
}

fn links(db: &Connection, t: &Tables) -> io::Result<Vec<Link>> {
    let mut stmt = db
        .prepare(&format!(
            "SELECT post_id, folder_name, marker_written, missing_acknowledged, kept_discord_name FROM {} ORDER BY folder_name",
            t.links
        ))
        .map_err(sql)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Link {
                post: r.get(0)?,
                name: r.get(1)?,
                written: r.get(2)?,
                acknowledged: r.get(3)?,
                kept_discord_name: r.get(4)?,
            })
        })
        .map_err(sql)?;
    rows.collect::<Result<_, _>>().map_err(sql)
}

/// Reconcile only exact historical matches and authenticated-by-local-state markers.
/// The checksum detects accidents, not a person who can modify both files and state.
pub(crate) fn reconcile(
    db: &Connection,
    namespace: UploadNamespace,
    root: &Path,
    customers: &[String],
) -> io::Result<Vec<IdentityWarning>> {
    let t = tables(namespace);
    let links = links(db, &t)?;
    let mut warnings = Vec::new();
    let mut markers = HashMap::new();
    let mut counts = HashMap::<String, usize>::new();
    for name in customers {
        let path = root.join(name).join(".metadata");
        match fs::read(&path) {
            Ok(bytes) => {
                let marker = serde_json::from_slice::<Marker>(&bytes)
                    .ok()
                    .filter(Marker::valid);
                if let Some(marker) = marker {
                    *counts.entry(marker.post_id.clone()).or_default() += 1;
                    markers.insert(name.clone(), Some(marker));
                } else {
                    markers.insert(name.clone(), None);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    let mut statement = db
        .prepare(&format!(
            "SELECT customer FROM uploaded_photos WHERE namespace = ?1 AND post_id IS NULL UNION SELECT p.{column} FROM {posts} p WHERE NOT EXISTS (SELECT 1 FROM {links} l WHERE l.post_id = p.post_id)",
            column = t.posts_column,
            posts = t.posts,
            links = t.links,
        ))
        .map_err(sql)?;
    let historical = statement
        .query_map([t.namespace], |row| row.get::<_, String>(0))
        .map_err(sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql)?;
    let mut missing_history = Vec::new();
    for name in historical {
        let dismissed: bool = db
            .query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM {} WHERE {} = ?1)",
                    t.dismissed, t.dismissed_column
                ),
                [&name],
                |row| row.get(0),
            )
            .map_err(sql)?;
        if !dismissed && !customers.contains(&name) && !links.iter().any(|link| link.name == name) {
            missing_history.push(name);
        }
    }
    for name in customers {
        let by_name = links.iter().find(|link| link.name == *name);
        match markers.get(name) {
            Some(Some(marker)) => {
                let by_post = links.iter().find(|link| link.post == marker.post_id);
                let problem = if counts[&marker.post_id] > 1 {
                    Some(IdentityProblem::DuplicatePost)
                } else if by_post.is_none() {
                    Some(IdentityProblem::UnknownPost)
                } else if by_post
                    .is_some_and(|link| link.name != *name && customers.contains(&link.name))
                    || by_name.is_some_and(|link| link.post != marker.post_id)
                {
                    Some(IdentityProblem::DuplicatePost)
                } else {
                    None
                };
                if let Some(problem) = problem {
                    warnings.push(IdentityWarning {
                        customer: name.clone(),
                        problem,
                        can_restore: false,
                    });
                    continue;
                }
                let existing: Option<String> = db
                    .query_row(
                        &format!(
                            "SELECT post_id FROM {} WHERE {} = ?1",
                            t.posts, t.posts_column
                        ),
                        [name],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(sql)?;
                if existing
                    .as_ref()
                    .is_some_and(|post| post != &marker.post_id)
                {
                    warnings.push(IdentityWarning {
                        customer: name.clone(),
                        problem: IdentityProblem::AmbiguousHistory,
                        can_restore: false,
                    });
                    continue;
                }
                let link = by_post.expect("verified linked marker");
                if marker.folder_name != *name {
                    warnings.push(IdentityWarning {
                        customer: name.clone(),
                        problem: IdentityProblem::Renamed {
                            old_name: link
                                .kept_discord_name
                                .clone()
                                .unwrap_or_else(|| marker.folder_name.clone()),
                            kept: false,
                        },
                        can_restore: false,
                    });
                } else if let Some(old_name) = &link.kept_discord_name {
                    warnings.push(IdentityWarning {
                        customer: name.clone(),
                        problem: IdentityProblem::Renamed {
                            old_name: old_name.clone(),
                            kept: true,
                        },
                        can_restore: false,
                    });
                }
                let transaction = db.unchecked_transaction().map_err(sql)?;
                if t.namespace == "customer" && link.name != *name {
                    move_delivery_details(&transaction, &link.name, name)?;
                }
                transaction.execute(&format!("UPDATE {} SET folder_name = ?1, marker_written = 1, missing_acknowledged = 0, marker_folder_name = ?3 WHERE post_id = ?2", t.links), (name, &marker.post_id, &marker.folder_name)).map_err(sql)?;
                transaction
                    .execute(
                        &format!(
                            "INSERT OR IGNORE INTO {} ({}, post_id) VALUES (?1, ?2)",
                            t.posts, t.posts_column
                        ),
                        (name, &marker.post_id),
                    )
                    .map_err(sql)?;
                transaction.commit().map_err(sql)?;
            }
            Some(None) => warnings.push(IdentityWarning {
                customer: name.clone(),
                problem: IdentityProblem::AlteredMarker,
                can_restore: by_name.is_some(),
            }),
            None => {
                if let Some(link) = by_name {
                    if link.written {
                        warnings.push(IdentityWarning {
                            customer: name.clone(),
                            problem: IdentityProblem::MissingMarker,
                            can_restore: true,
                        });
                    } else {
                        write_marker(root, name, &link.post, false)?;
                        db.execute(
                            &format!(
                                "UPDATE {} SET marker_written = 1 WHERE post_id = ?1",
                                t.links
                            ),
                            [&link.post],
                        )
                        .map_err(sql)?;
                    }
                } else {
                    let has_history: bool = db
                        .query_row(
                            &format!(
                                "SELECT EXISTS(SELECT 1 FROM {} WHERE {} = ?1 UNION ALL SELECT 1 FROM uploaded_photos WHERE namespace = ?2 AND customer = ?1)",
                                t.posts, t.posts_column
                            ),
                            (name, t.namespace),
                            |r| r.get(0),
                        )
                        .map_err(sql)?;
                    if has_history {
                        warnings.push(IdentityWarning {
                            customer: name.clone(),
                            problem: IdentityProblem::AmbiguousHistory,
                            can_restore: false,
                        });
                    } else if !missing_history.is_empty()
                        || links.iter().any(|link| {
                            !link.acknowledged
                                && !customers.contains(&link.name)
                                && !markers.values().any(|marker| {
                                    marker.as_ref().is_some_and(|m| m.post_id == link.post)
                                })
                        })
                    {
                        warnings.push(IdentityWarning {
                            customer: name.clone(),
                            problem: IdentityProblem::UnresolvedCustomer,
                            can_restore: false,
                        });
                    }
                }
            }
        }
    }
    for link in &links {
        if !link.acknowledged
            && !customers.contains(&link.name)
            && !markers
                .values()
                .any(|marker| marker.as_ref().is_some_and(|m| m.post_id == link.post))
        {
            warnings.push(IdentityWarning {
                customer: link.name.clone(),
                problem: IdentityProblem::MissingFolder,
                can_restore: false,
            });
        }
    }
    for name in missing_history {
        warnings.push(IdentityWarning {
            customer: name,
            problem: IdentityProblem::MissingFolder,
            can_restore: false,
        });
    }
    Ok(warnings)
}

pub(crate) fn remember(
    db: &Connection,
    namespace: UploadNamespace,
    root: &Path,
    name: &str,
    post: &str,
) -> io::Result<()> {
    let t = tables(namespace);
    db.execute(
        &format!(
            "INSERT INTO {} (post_id, folder_name) VALUES (?1, ?2) ON CONFLICT(post_id) DO NOTHING",
            t.links
        ),
        (post, name),
    )
    .map_err(sql)?;
    let linked: String = db
        .query_row(
            &format!("SELECT folder_name FROM {} WHERE post_id = ?1", t.links),
            [post],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if linked != name {
        return Err(io::Error::other(
            "the post is already linked to another folder",
        ));
    }
    let warnings = reconcile(db, namespace, root, &[name.to_owned()])?;
    if warnings.iter().any(|w| {
        w.customer == name && !matches!(w.problem, IdentityProblem::Renamed { kept: true, .. })
    }) {
        return Err(io::Error::other(
            "the folder's identity marker needs attention",
        ));
    }
    Ok(())
}

pub(crate) fn restore(
    db: &Connection,
    namespace: UploadNamespace,
    root: &Path,
    name: &str,
) -> io::Result<()> {
    let t = tables(namespace);
    let (post, marker_name): (String, Option<String>) = db
        .query_row(
            &format!(
                "SELECT post_id, marker_folder_name FROM {} WHERE folder_name = ?1 AND marker_written = 1",
                t.links
            ),
            [name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(sql)?;
    write_marker_named(
        root,
        name,
        &post,
        marker_name.as_deref().unwrap_or(name),
        true,
    )
}

pub(crate) fn decide_rename(
    db: &Connection,
    namespace: UploadNamespace,
    root: &Path,
    name: &str,
    old_name: &str,
    keep: bool,
) -> io::Result<()> {
    let t = tables(namespace);
    let post: String = db
        .query_row(
            &format!("SELECT post_id FROM {} WHERE folder_name = ?1", t.links),
            [name],
            |row| row.get(0),
        )
        .map_err(sql)?;
    write_marker(root, name, &post, true)?;
    db.execute(
        &format!(
            "UPDATE {} SET kept_discord_name = ?1, marker_folder_name = ?3 WHERE post_id = ?2",
            t.links
        ),
        (if keep { Some(old_name) } else { None }, &post, name),
    )
    .map_err(sql)?;
    Ok(())
}

pub(crate) fn resolve(
    db: &Connection,
    namespace: UploadNamespace,
    root: &Path,
    name: &str,
    post: &str,
    historical: Option<&str>,
) -> io::Result<()> {
    let t = tables(namespace);
    let Tables {
        links,
        dismissed,
        dismissed_column,
        posts,
        posts_column,
        namespace,
    } = t;
    let old: Option<String> = db
        .query_row(
            &format!("SELECT folder_name FROM {links} WHERE post_id = ?1"),
            [post],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?;
    if old
        .as_ref()
        .is_some_and(|old| old != name && root.join(old).exists())
    {
        return Err(io::Error::other(
            "the post is already linked to an existing folder",
        ));
    }
    let conflict: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM uploaded_photos WHERE namespace = ?3 AND customer = ?1 AND post_id IS NOT NULL AND post_id <> ?2)",
            (name, post, namespace),
            |r| r.get(0),
        )
        .map_err(sql)?;
    if conflict {
        return Err(io::Error::other(
            "the folder already has uploads linked to another post",
        ));
    }
    if let Some(historical) = historical {
        let conflict: bool = db
            .query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM uploaded_photos WHERE namespace = ?3 AND customer = ?1 AND post_id IS NOT NULL AND post_id <> ?2 UNION ALL SELECT 1 FROM {posts} WHERE {posts_column} = ?1 AND post_id <> ?2)"),
                (historical, post, namespace),
                |r| r.get(0),
            )
            .map_err(sql)?;
        if conflict {
            return Err(io::Error::other(
                "historical uploads are linked to a different post",
            ));
        }
    }
    let transaction = db.unchecked_transaction().map_err(sql)?;
    transaction.execute(&format!("INSERT INTO {links} (post_id, folder_name, marker_written) VALUES (?1, ?2, 1) ON CONFLICT(post_id) DO UPDATE SET folder_name = excluded.folder_name, marker_written = 1, missing_acknowledged = 0"), (post, name)).map_err(sql)?;
    transaction.execute(&format!("INSERT INTO {posts} ({posts_column}, post_id) VALUES (?1, ?2) ON CONFLICT({posts_column}) DO UPDATE SET post_id = excluded.post_id"), (name, post)).map_err(sql)?;
    let backfill = "UPDATE uploaded_photos SET post_id = ?1 WHERE namespace = ?3 AND customer = ?2 AND post_id IS NULL";
    transaction
        .execute(backfill, (post, name, namespace))
        .map_err(sql)?;
    if let Some(historical) = historical {
        transaction
            .execute(backfill, (post, historical, namespace))
            .map_err(sql)?;
        transaction.execute(&format!("INSERT INTO {posts} ({posts_column}, post_id) VALUES (?1, ?2) ON CONFLICT({posts_column}) DO NOTHING"), (historical, post)).map_err(sql)?;
        transaction
            .execute(
                &format!("INSERT OR IGNORE INTO {dismissed} ({dismissed_column}) VALUES (?1)"),
                [historical],
            )
            .map_err(sql)?;
    }
    let marker_path = root.join(name).join(".metadata");
    if marker_path.exists() {
        let marker =
            serde_json::from_slice::<Marker>(&fs::read(marker_path)?).map_err(io::Error::other)?;
        if !marker.valid() || marker.post_id != post {
            return Err(io::Error::other(
                "the existing marker does not match the selected post",
            ));
        }
    } else {
        write_marker(root, name, post, false)?;
    }
    transaction.commit().map_err(sql)
}

pub(crate) fn acknowledge_missing(
    db: &Connection,
    namespace: UploadNamespace,
    name: &str,
) -> io::Result<()> {
    let t = tables(namespace);
    let transaction = db.unchecked_transaction().map_err(sql)?;
    transaction
        .execute(
            &format!(
                "UPDATE {} SET missing_acknowledged = 1 WHERE folder_name = ?1",
                t.links
            ),
            [name],
        )
        .map_err(sql)?;
    transaction
        .execute(
            &format!(
                "INSERT OR IGNORE INTO {} ({}) VALUES (?1)",
                t.dismissed, t.dismissed_column
            ),
            [name],
        )
        .map_err(sql)?;
    transaction.commit().map_err(sql)
}
