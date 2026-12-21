//! Local Customer links and their accidental-edit markers.
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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

fn links(db: &Connection) -> io::Result<Vec<Link>> {
    let mut stmt = db
        .prepare(
            "SELECT post_id, folder_name, marker_written, missing_acknowledged, kept_discord_name FROM customer_links ORDER BY folder_name",
        )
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
    root: &Path,
    customers: &[String],
) -> io::Result<Vec<IdentityWarning>> {
    let links = links(db)?;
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
    let mut statement = db.prepare("SELECT customer FROM uploaded_photos WHERE post_id IS NULL UNION SELECT p.customer FROM customer_posts p WHERE NOT EXISTS (SELECT 1 FROM customer_links l WHERE l.post_id = p.post_id)").map_err(sql)?;
    let historical = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(sql)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql)?;
    let mut missing_history = Vec::new();
    for name in historical {
        let dismissed: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM dismissed_customer_history WHERE customer = ?1)",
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
                        "SELECT post_id FROM customer_posts WHERE customer = ?1",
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
                db.execute("UPDATE customer_links SET folder_name = ?1, marker_written = 1, missing_acknowledged = 0, marker_folder_name = ?3 WHERE post_id = ?2", (name, &marker.post_id, &marker.folder_name)).map_err(sql)?;
                db.execute(
                    "INSERT OR IGNORE INTO customer_posts (customer, post_id) VALUES (?1, ?2)",
                    (name, &marker.post_id),
                )
                .map_err(sql)?;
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
                            "UPDATE customer_links SET marker_written = 1 WHERE post_id = ?1",
                            [&link.post],
                        )
                        .map_err(sql)?;
                    }
                } else {
                    let has_history: bool = db
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM customer_posts WHERE customer = ?1 UNION ALL SELECT 1 FROM uploaded_photos WHERE customer = ?1)",
                            [name],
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

pub(crate) fn remember(db: &Connection, root: &Path, name: &str, post: &str) -> io::Result<()> {
    db.execute("INSERT INTO customer_links (post_id, folder_name) VALUES (?1, ?2) ON CONFLICT(post_id) DO NOTHING", (post, name)).map_err(sql)?;
    let linked: String = db
        .query_row(
            "SELECT folder_name FROM customer_links WHERE post_id = ?1",
            [post],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if linked != name {
        return Err(io::Error::other(
            "Customer Post is already linked to another folder",
        ));
    }
    let warnings = reconcile(db, root, &[name.to_owned()])?;
    if warnings.iter().any(|w| {
        w.customer == name && !matches!(w.problem, IdentityProblem::Renamed { kept: true, .. })
    }) {
        return Err(io::Error::other("Customer marker needs attention"));
    }
    Ok(())
}

pub(crate) fn restore(db: &Connection, root: &Path, name: &str) -> io::Result<()> {
    let (post, marker_name): (String, Option<String>) = db
        .query_row(
            "SELECT post_id, marker_folder_name FROM customer_links WHERE folder_name = ?1 AND marker_written = 1",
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
    root: &Path,
    name: &str,
    old_name: &str,
    keep: bool,
) -> io::Result<()> {
    let post: String = db
        .query_row(
            "SELECT post_id FROM customer_links WHERE folder_name = ?1",
            [name],
            |row| row.get(0),
        )
        .map_err(sql)?;
    write_marker(root, name, &post, true)?;
    db.execute(
        "UPDATE customer_links SET kept_discord_name = ?1, marker_folder_name = ?3 WHERE post_id = ?2",
        (if keep { Some(old_name) } else { None }, &post, name),
    )
    .map_err(sql)?;
    Ok(())
}

pub(crate) fn resolve(
    db: &Connection,
    root: &Path,
    name: &str,
    post: &str,
    historical: Option<&str>,
) -> io::Result<()> {
    let old: Option<String> = db
        .query_row(
            "SELECT folder_name FROM customer_links WHERE post_id = ?1",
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
            "Customer Post is already linked to an existing folder",
        ));
    }
    let conflict: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM uploaded_photos WHERE customer = ?1 AND post_id IS NOT NULL AND post_id <> ?2)", (name, post), |r| r.get(0)).map_err(sql)?;
    if conflict {
        return Err(io::Error::other(
            "Customer already has uploads linked to another post",
        ));
    }
    if let Some(historical) = historical {
        let conflict: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM uploaded_photos WHERE customer = ?1 AND post_id IS NOT NULL AND post_id <> ?2 UNION ALL SELECT 1 FROM customer_posts WHERE customer = ?1 AND post_id <> ?2)", (historical, post), |r| r.get(0)).map_err(sql)?;
        if conflict {
            return Err(io::Error::other(
                "Historical uploads are linked to a different Customer Post",
            ));
        }
    }
    let transaction = db.unchecked_transaction().map_err(sql)?;
    transaction.execute("INSERT INTO customer_links (post_id, folder_name, marker_written) VALUES (?1, ?2, 1) ON CONFLICT(post_id) DO UPDATE SET folder_name = excluded.folder_name, marker_written = 1, missing_acknowledged = 0", (post, name)).map_err(sql)?;
    transaction.execute("INSERT INTO customer_posts (customer, post_id) VALUES (?1, ?2) ON CONFLICT(customer) DO UPDATE SET post_id = excluded.post_id", (name, post)).map_err(sql)?;
    transaction
        .execute(
            "UPDATE uploaded_photos SET post_id = ?1 WHERE customer = ?2 AND post_id IS NULL",
            (post, name),
        )
        .map_err(sql)?;
    if let Some(historical) = historical {
        transaction
            .execute(
                "UPDATE uploaded_photos SET post_id = ?1 WHERE customer = ?2 AND post_id IS NULL",
                (post, historical),
            )
            .map_err(sql)?;
        transaction.execute("INSERT INTO customer_posts (customer, post_id) VALUES (?1, ?2) ON CONFLICT(customer) DO NOTHING", (historical, post)).map_err(sql)?;
        transaction
            .execute(
                "INSERT OR IGNORE INTO dismissed_customer_history (customer) VALUES (?1)",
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
                "Existing marker does not match the selected Customer Post",
            ));
        }
    } else {
        write_marker(root, name, post, false)?;
    }
    transaction.commit().map_err(sql)
}

pub(crate) fn acknowledge_missing(db: &Connection, name: &str) -> io::Result<()> {
    let transaction = db.unchecked_transaction().map_err(sql)?;
    transaction
        .execute(
            "UPDATE customer_links SET missing_acknowledged = 1 WHERE folder_name = ?1",
            [name],
        )
        .map_err(sql)?;
    transaction
        .execute(
            "INSERT OR IGNORE INTO dismissed_customer_history (customer) VALUES (?1)",
            [name],
        )
        .map_err(sql)?;
    transaction.commit().map_err(sql)
}
