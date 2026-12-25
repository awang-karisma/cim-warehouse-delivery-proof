//! The upload ledger: what has been uploaded, kept in the app's SQLite
//! database in the app's data folder (never in the Proof Folder; see
//! `database`). A photo is Pending when its (Customer, Delivery Date, content
//! hash) has no entry, which covers restarts, renames and duplicate copies.
//! The engine records a photo only after Discord confirmed its message, so a
//! crash can at worst re-upload.

use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};

use crate::database;
use crate::proof_forum::{AttachmentId, CustomerPostId, MessageId};

/// One uploaded Proof Photo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadedPhoto {
    pub customer: String,
    pub delivery_date: Date,
    pub content_hash: String,
    pub message_id: MessageId,
    pub attachment_id: AttachmentId,
    pub local_path: PathBuf,
}

/// One ledger entry of an uploaded photo, as verify and free space check it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UploadRecord {
    pub entry: i64,
    /// `None` when no post is known for the entry, so it can't be checked.
    pub post: Option<CustomerPostId>,
    pub message_id: MessageId,
    pub attachment_id: AttachmentId,
}

/// An uploaded Proof Photo as the ledger lists it for a Delivery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerPhoto {
    pub message_id: MessageId,
    pub attachment_id: AttachmentId,
    pub file_name: String,
    /// The Customer Post the photo went to; `None` for rows from before
    /// posts were recorded per photo.
    pub post_id: Option<CustomerPostId>,
}

/// The Responsible Staff and Courier of a Delivery; `None` when not set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryDetails {
    pub responsible_staff: Option<String>,
    pub courier: Option<String>,
}

impl DeliveryDetails {
    /// Each name trimmed and on one line, with runs of whitespace as one
    /// space; a name left empty is not set.
    pub fn normalized(&self) -> Self {
        let name = |name: &Option<String>| {
            name.as_deref()
                .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|n| !n.is_empty())
        };
        Self {
            responsible_staff: name(&self.responsible_staff),
            courier: name(&self.courier),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.responsible_staff.is_none() && self.courier.is_none()
    }
}

/// Every Responsible Staff and Courier name set on a Delivery, each once,
/// alphabetical ignoring case: what the name pickers offer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownNames {
    pub responsible_staff: Vec<String>,
    pub couriers: Vec<String>,
}

/// A message the app posted for a Delivery, and the names its label shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryMessage {
    pub post: CustomerPostId,
    pub message: MessageId,
    pub shown: DeliveryDetails,
}

/// Independent upload archives share one SQLite file but never share history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadNamespace {
    Customer,
    Supplier,
}

impl UploadNamespace {
    fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Supplier => "supplier",
        }
    }
}

/// The table naming each archive's posts, and its name column.
fn archive_posts(namespace: UploadNamespace) -> (&'static str, &'static str) {
    match namespace {
        UploadNamespace::Customer => ("customer_posts", "customer"),
        UploadNamespace::Supplier => ("supplier_posts", "supplier"),
    }
}

pub struct UploadLedger {
    connection: Connection,
}

fn io_error(error: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::other(error)
}

impl UploadLedger {
    /// Opens the database at `path`, creating and migrating it as needed.
    pub fn open(path: &Path) -> io::Result<Self> {
        let connection = database::open(path).map_err(io_error)?;
        Ok(Self { connection })
    }
    /// Reconciles the identity markers of the folders `names` under `root`
    /// with the links of the `namespace` archive.
    pub(crate) fn reconcile_identity(
        &self,
        namespace: UploadNamespace,
        root: &Path,
        names: &[String],
    ) -> io::Result<Vec<crate::folder_identity::IdentityWarning>> {
        crate::folder_identity::reconcile(&self.connection, namespace, root, names)
    }

    pub(crate) fn remember_link(
        &self,
        namespace: UploadNamespace,
        root: &Path,
        name: &str,
        post: &CustomerPostId,
    ) -> io::Result<()> {
        crate::folder_identity::remember(&self.connection, namespace, root, name, &post.0)
    }

    pub(crate) fn restore_marker(
        &self,
        namespace: UploadNamespace,
        root: &Path,
        name: &str,
    ) -> io::Result<()> {
        crate::folder_identity::restore(&self.connection, namespace, root, name)
    }

    pub(crate) fn decide_rename(
        &self,
        namespace: UploadNamespace,
        root: &Path,
        name: &str,
        old_name: &str,
        keep: bool,
    ) -> io::Result<()> {
        crate::folder_identity::decide_rename(
            &self.connection,
            namespace,
            root,
            name,
            old_name,
            keep,
        )
    }

    pub(crate) fn resolve_identity(
        &self,
        namespace: UploadNamespace,
        root: &Path,
        name: &str,
        post: &CustomerPostId,
        historical: Option<&str>,
    ) -> io::Result<()> {
        crate::folder_identity::resolve(
            &self.connection,
            namespace,
            root,
            name,
            &post.0,
            historical,
        )
    }

    pub(crate) fn post_available_for_customer(
        &self,
        customer: &str,
        post: &CustomerPostId,
    ) -> io::Result<bool> {
        self.connection.query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM customer_links WHERE post_id = ?2 AND folder_name <> ?1 UNION ALL SELECT 1 FROM customer_posts WHERE post_id = ?2 AND customer <> ?1 AND NOT EXISTS (SELECT 1 FROM customer_links WHERE post_id = ?2 AND folder_name = ?1) UNION ALL SELECT 1 FROM customer_posts WHERE customer = ?1 AND post_id <> ?2)",
            (customer, &post.0), |row| row.get(0),
        ).map_err(io_error)
    }

    pub(crate) fn approved_new_customer(
        &self,
        customer: &str,
        existing_title: &str,
    ) -> io::Result<bool> {
        self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM approved_new_customers WHERE customer = ?1 AND existing_title = ?2)",
            (customer, existing_title),
            |row| row.get(0),
        ).map_err(io_error)
    }

    pub(crate) fn approve_new_customer(
        &self,
        customer: &str,
        existing_title: &str,
    ) -> io::Result<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO approved_new_customers (customer, existing_title) VALUES (?1, ?2)",
            (customer, existing_title),
        ).map_err(io_error)?;
        Ok(())
    }

    pub(crate) fn acknowledge_missing(
        &self,
        namespace: UploadNamespace,
        name: &str,
    ) -> io::Result<()> {
        crate::folder_identity::acknowledge_missing(&self.connection, namespace, name)
    }

    pub fn customer_post(&self, customer: &str) -> io::Result<Option<CustomerPostId>> {
        self.archive_post(UploadNamespace::Customer, customer)
    }

    pub fn supplier_post(&self, supplier: &str) -> io::Result<Option<CustomerPostId>> {
        self.archive_post(UploadNamespace::Supplier, supplier)
    }

    pub fn archive_post(
        &self,
        namespace: UploadNamespace,
        name: &str,
    ) -> io::Result<Option<CustomerPostId>> {
        let (table, column) = archive_posts(namespace);
        self.connection
            .query_row(
                &format!("SELECT post_id FROM {table} WHERE {column} = ?1"),
                [name],
                |row| row.get(0),
            )
            .optional()
            .map(|post| post.map(CustomerPostId))
            .map_err(io_error)
    }

    /// The Responsible Staff member recorded for a Delivery, if assigned.
    pub fn delivery_staff(&self, customer: &str, date: Date) -> io::Result<Option<String>> {
        self.connection
            .query_row(
                "SELECT staff FROM delivery_staff WHERE customer = ?1 AND delivery_date = ?2",
                (customer, date.to_string()),
                |row| row.get(0),
            )
            .optional()
            .map_err(io_error)
    }

    pub(crate) fn set_delivery_staff(
        &self,
        customer: &str,
        date: Date,
        staff: Option<&str>,
    ) -> io::Result<()> {
        if let Some(staff) = staff {
            self.connection.execute(
                "INSERT INTO delivery_staff (customer, delivery_date, staff) VALUES (?1, ?2, ?3) ON CONFLICT(customer, delivery_date) DO UPDATE SET staff = excluded.staff",
                (customer, date.to_string(), staff),
            ).map_err(io_error)?;
        }
        Ok(())
    }

    /// The Responsible Staff and Courier of a Delivery.
    pub fn delivery_details(&self, customer: &str, date: Date) -> io::Result<DeliveryDetails> {
        self.connection
            .query_row(
                "SELECT (SELECT staff FROM delivery_staff WHERE customer = ?1 AND delivery_date = ?2),
                        (SELECT courier FROM delivery_couriers WHERE customer = ?1 AND delivery_date = ?2)",
                (customer, date.to_string()),
                |row| {
                    Ok(DeliveryDetails {
                        responsible_staff: row.get(0)?,
                        courier: row.get(1)?,
                    })
                },
            )
            .map_err(io_error)
    }

    /// Sets both names of a Delivery; a name that is `None` is cleared.
    pub(crate) fn set_delivery_details(
        &mut self,
        customer: &str,
        date: Date,
        details: &DeliveryDetails,
    ) -> io::Result<()> {
        let transaction = self.connection.transaction().map_err(io_error)?;
        let date = date.to_string();
        for (table, column, value) in [
            ("delivery_staff", "staff", &details.responsible_staff),
            ("delivery_couriers", "courier", &details.courier),
        ] {
            match value {
                Some(name) => transaction.execute(
                    &format!("INSERT INTO {table} (customer, delivery_date, {column}) VALUES (?1, ?2, ?3) ON CONFLICT(customer, delivery_date) DO UPDATE SET {column} = excluded.{column}"),
                    (customer, &date, name),
                ),
                None => transaction.execute(
                    &format!("DELETE FROM {table} WHERE customer = ?1 AND delivery_date = ?2"),
                    (customer, &date),
                ),
            }
            .map_err(io_error)?;
        }
        transaction.commit().map_err(io_error)
    }

    pub fn known_names(&self) -> io::Result<KnownNames> {
        let names = |sql: &str| -> io::Result<Vec<String>> {
            let mut statement = self.connection.prepare(sql).map_err(io_error)?;
            statement
                .query_map([], |row| row.get(0))
                .map_err(io_error)?
                .collect::<Result<_, _>>()
                .map_err(io_error)
        };
        Ok(KnownNames {
            responsible_staff: names(
                "SELECT DISTINCT staff FROM delivery_staff ORDER BY lower(staff), staff",
            )?,
            couriers: names(
                "SELECT DISTINCT courier FROM delivery_couriers ORDER BY lower(courier), courier",
            )?,
        })
    }

    /// The messages posted for a Customer's Delivery, in posting order, with
    /// the names each label shows.
    pub(crate) fn delivery_messages(
        &self,
        customer: &str,
        date: Date,
    ) -> io::Result<Vec<DeliveryMessage>> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT COALESCE(u.post_id, p.post_id), u.message_id, m.staff, m.courier
                 FROM uploaded_photos u
                 LEFT JOIN customer_posts p ON p.customer = ?1
                 LEFT JOIN message_details m ON m.message_id = u.message_id
                 WHERE u.namespace = 'customer' AND u.delivery_date = ?2
                   AND (u.post_id = p.post_id OR (u.post_id IS NULL AND u.customer = ?1))
                 GROUP BY u.message_id
                 ORDER BY min(u.id)",
            )
            .map_err(io_error)?;
        let rows = statement
            .query_map((customer, date.to_string()), |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, String>(1)?,
                    DeliveryDetails {
                        responsible_staff: row.get(2)?,
                        courier: row.get(3)?,
                    },
                ))
            })
            .map_err(io_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(io_error)?;
        Ok(rows
            .into_iter()
            .filter_map(|(post, message, shown)| {
                Some(DeliveryMessage {
                    post: CustomerPostId(post?),
                    message: MessageId(message),
                    shown,
                })
            })
            .collect())
    }

    /// Notes the names a posted message's label shows.
    pub(crate) fn record_message_details(
        &self,
        message: &MessageId,
        shown: &DeliveryDetails,
    ) -> io::Result<()> {
        self.connection
            .execute(
                "INSERT INTO message_details (message_id, staff, courier) VALUES (?1, ?2, ?3) ON CONFLICT(message_id) DO UPDATE SET staff = excluded.staff, courier = excluded.courier",
                (&message.0, &shown.responsible_staff, &shown.courier),
            )
            .map(drop)
            .map_err(io_error)
    }

    /// The Customer Deliveries with a message whose label shows other names
    /// than the Delivery has now.
    pub(crate) fn deliveries_with_stale_labels(&self) -> io::Result<Vec<(String, Date)>> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT DISTINCT p.customer, u.delivery_date
                 FROM uploaded_photos u
                 JOIN customer_posts p ON p.post_id = COALESCE(
                     u.post_id, (SELECT post_id FROM customer_posts WHERE customer = u.customer))
                 LEFT JOIN message_details m ON m.message_id = u.message_id
                 LEFT JOIN delivery_staff s
                     ON s.customer = p.customer AND s.delivery_date = u.delivery_date
                 LEFT JOIN delivery_couriers c
                     ON c.customer = p.customer AND c.delivery_date = u.delivery_date
                 WHERE u.namespace = 'customer'
                   -- A folder renamed outside the app leaves its old name in
                   -- customer_posts; only the name it is linked by now counts.
                   AND NOT EXISTS (SELECT 1 FROM customer_links l
                       WHERE l.post_id = p.post_id AND l.folder_name <> p.customer)
                   AND (m.staff IS NOT s.staff OR m.courier IS NOT c.courier)
                 ORDER BY p.customer, u.delivery_date",
            )
            .map_err(io_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(io_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(io_error)?;
        rows.into_iter()
            .map(|(customer, date)| Ok((customer, date.parse().map_err(io_error)?)))
            .collect()
    }

    pub(crate) fn organization_draft(
        &self,
        intake: &str,
        proof: &str,
    ) -> io::Result<Option<String>> {
        self.connection.query_row(
            "SELECT state FROM organization_drafts WHERE intake_folder = ?1 AND proof_folder = ?2",
            (intake, proof), |row| row.get(0),
        ).optional().map_err(io_error)
    }

    pub(crate) fn save_organization_draft(
        &self,
        intake: &str,
        proof: &str,
        state: &str,
    ) -> io::Result<()> {
        self.connection.execute(
            "INSERT INTO organization_drafts (intake_folder, proof_folder, state) VALUES (?1, ?2, ?3) ON CONFLICT(intake_folder, proof_folder) DO UPDATE SET state = excluded.state",
            (intake, proof, state),
        ).map(drop).map_err(io_error)
    }

    pub(crate) fn delete_organization_draft(&self, intake: &str, proof: &str) -> io::Result<()> {
        self.connection
            .execute(
                "DELETE FROM organization_drafts WHERE intake_folder = ?1 AND proof_folder = ?2",
                (intake, proof),
            )
            .map(drop)
            .map_err(io_error)
    }

    pub(crate) fn record_held_photo(
        &self,
        source: &str,
        holding: &str,
        reason: &str,
        hash: &str,
        moved: bool,
    ) -> io::Result<()> {
        self.connection.execute(
            "INSERT INTO held_photos (source_path, holding_path, reason, content_hash, moved) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(holding_path) DO UPDATE SET moved = excluded.moved WHERE source_path = excluded.source_path AND reason = excluded.reason AND content_hash = excluded.content_hash AND (held_photos.moved = 0 OR excluded.moved = 1)",
            (source, holding, reason, hash, moved),
        ).and_then(|count| if count == 1 { Ok(()) } else { Err(rusqlite::Error::InvalidQuery) }).map_err(io_error)
    }

    pub(crate) fn update_held_reason(
        &self,
        holding: &str,
        hash: &str,
        reason: &str,
    ) -> io::Result<()> {
        self.connection.execute(
            "UPDATE held_photos SET reason = ?3 WHERE holding_path = ?1 AND content_hash = ?2 AND moved = 1",
            (holding, hash, reason),
        ).and_then(|count| if count == 1 { Ok(()) } else { Err(rusqlite::Error::InvalidQuery) }).map_err(io_error)
    }

    pub(crate) fn held_photo_hash(
        &self,
        source: &str,
        holding: &str,
        reason: &str,
    ) -> io::Result<Option<String>> {
        self.connection.query_row("SELECT content_hash FROM held_photos WHERE source_path = ?1 AND holding_path = ?2 AND reason = ?3", (source, holding, reason), |row| row.get(0)).optional().map_err(io_error)
    }

    pub(crate) fn held_photo_rows(&self) -> io::Result<Vec<(String, String, String, bool)>> {
        let mut statement = self.connection.prepare(
            "SELECT source_path, holding_path, reason, moved FROM held_photos ORDER BY holding_path"
        ).map_err(io_error)?;
        statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(io_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(io_error)
    }
    pub(crate) fn remove_held_photo(&self, path: &str) -> io::Result<()> {
        self.connection
            .execute("DELETE FROM held_photos WHERE holding_path = ?1", [path])
            .map(drop)
            .map_err(io_error)
    }

    /// Remembers the Customer Post of `customer`.
    pub fn record_customer_post(
        &mut self,
        customer: &str,
        post: &CustomerPostId,
    ) -> io::Result<()> {
        self.record_archive_post(UploadNamespace::Customer, customer, post)
    }

    pub fn record_supplier_post(
        &mut self,
        supplier: &str,
        post: &CustomerPostId,
    ) -> io::Result<()> {
        self.record_archive_post(UploadNamespace::Supplier, supplier, post)
    }

    pub fn record_archive_post(
        &mut self,
        namespace: UploadNamespace,
        name: &str,
        post: &CustomerPostId,
    ) -> io::Result<()> {
        let (table, column) = archive_posts(namespace);
        self.connection.execute(
            &format!("INSERT INTO {table} ({column}, post_id) VALUES (?1, ?2) ON CONFLICT ({column}) DO UPDATE SET post_id = excluded.post_id"),
            (name, &post.0),
        ).map(drop).map_err(io_error)
    }

    pub fn is_uploaded(
        &self,
        customer: &str,
        delivery_date: Date,
        content_hash: &str,
    ) -> io::Result<bool> {
        self.is_uploaded_in(
            UploadNamespace::Customer,
            customer,
            delivery_date,
            content_hash,
        )
    }

    pub fn is_uploaded_in(
        &self,
        namespace: UploadNamespace,
        name: &str,
        delivery_date: Date,
        content_hash: &str,
    ) -> io::Result<bool> {
        let (table, column) = archive_posts(namespace);
        self.connection
            .query_row(
                &format!(
                    "SELECT EXISTS (SELECT 1 FROM uploaded_photos
                     WHERE namespace = ?4 AND delivery_date = ?2 AND content_hash = ?3 AND (
                       post_id = (SELECT post_id FROM {table} WHERE {column} = ?1)
                       OR (post_id IS NULL AND customer = ?1)))"
                ),
                (
                    name,
                    delivery_date.to_string(),
                    content_hash,
                    namespace.as_str(),
                ),
                |row| row.get(0),
            )
            .map_err(io_error)
    }

    /// Where Discord confirmed the photo with this content hash in this
    /// Delivery: the same entries [`Self::is_uploaded_in`] finds, each with
    /// its Customer (or Supplier) Post. An entry from before posts were
    /// recorded per photo falls back to the name's current post.
    pub(crate) fn upload_records_in(
        &self,
        namespace: UploadNamespace,
        name: &str,
        delivery_date: Date,
        content_hash: &str,
    ) -> io::Result<Vec<UploadRecord>> {
        let (table, column) = archive_posts(namespace);
        let sql = format!(
            "SELECT id, COALESCE(post_id, (SELECT post_id FROM {table} WHERE {column} = ?1)), message_id, attachment_id
             FROM uploaded_photos
             WHERE namespace = ?4 AND delivery_date = ?2 AND content_hash = ?3 AND (
               post_id = (SELECT post_id FROM {table} WHERE {column} = ?1)
               OR (post_id IS NULL AND customer = ?1))
             ORDER BY id"
        );
        let mut statement = self.connection.prepare(&sql).map_err(io_error)?;
        statement
            .query_map(
                (
                    name,
                    delivery_date.to_string(),
                    content_hash,
                    namespace.as_str(),
                ),
                |row| {
                    Ok(UploadRecord {
                        entry: row.get(0)?,
                        post: row.get::<_, Option<String>>(1)?.map(CustomerPostId),
                        message_id: MessageId(row.get(2)?),
                        attachment_id: AttachmentId(row.get(3)?),
                    })
                },
            )
            .map_err(io_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(io_error)
    }

    /// Forgets upload entries whose Discord copy is gone, all or none, so
    /// their photos are Pending again and the next pass uploads them.
    pub(crate) fn forget_uploads(&mut self, entries: &[i64]) -> io::Result<()> {
        let transaction = self.connection.transaction().map_err(io_error)?;
        for entry in entries {
            transaction
                .execute("DELETE FROM uploaded_photos WHERE id = ?1", [entry])
                .map_err(io_error)?;
        }
        transaction.commit().map_err(io_error)
    }

    /// The uploaded Proof Photos of one Delivery, in upload order, as the
    /// gallery needs them to find their Discord messages.
    pub fn delivery_photos(
        &self,
        namespace: UploadNamespace,
        name: &str,
        delivery_date: Date,
    ) -> io::Result<Vec<LedgerPhoto>> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT message_id, attachment_id, local_path, post_id FROM uploaded_photos
                 WHERE namespace = ?1 AND customer = ?2 AND delivery_date = ?3
                 ORDER BY rowid",
            )
            .map_err(io_error)?;
        let rows = statement
            .query_map(
                (namespace.as_str(), name, delivery_date.to_string()),
                |row| {
                    let path: String = row.get(2)?;
                    Ok(LedgerPhoto {
                        message_id: MessageId(row.get(0)?),
                        attachment_id: AttachmentId(row.get(1)?),
                        file_name: Path::new(&path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or(path),
                        post_id: row.get::<_, Option<String>>(3)?.map(CustomerPostId),
                    })
                },
            )
            .map_err(io_error)?;
        rows.collect::<Result<_, _>>().map_err(io_error)
    }

    /// Records photos Discord has confirmed, all or none, in the Customer namespace.
    pub fn record_uploaded(&mut self, photos: &[UploadedPhoto]) -> io::Result<()> {
        self.record_uploaded_in(UploadNamespace::Customer, photos)
    }

    pub fn record_uploaded_in(
        &mut self,
        namespace: UploadNamespace,
        photos: &[UploadedPhoto],
    ) -> io::Result<()> {
        let transaction = self.connection.transaction().map_err(io_error)?;
        let (table, column) = archive_posts(namespace);
        {
            let mut insert = transaction.prepare(&format!(
                "INSERT INTO uploaded_photos (customer, delivery_date, content_hash, message_id, attachment_id, local_path, post_id, namespace)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT post_id FROM {table} WHERE {column} = ?1), ?7)"
            )).map_err(io_error)?;
            for p in photos {
                insert
                    .execute((
                        &p.customer,
                        p.delivery_date.to_string(),
                        &p.content_hash,
                        &p.message_id.0,
                        &p.attachment_id.0,
                        p.local_path.to_string_lossy(),
                        namespace.as_str(),
                    ))
                    .map_err(io_error)?;
            }
        }
        transaction.commit().map_err(io_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use std::fs;

    fn photo(hash: &str) -> UploadedPhoto {
        UploadedPhoto {
            customer: "Puskesmas Ubung".into(),
            delivery_date: date(2026, 12, 17),
            content_hash: hash.into(),
            message_id: MessageId("11".into()),
            attachment_id: AttachmentId("12".into()),
            local_path: "Puskesmas Ubung/2026-12-17/a.jpg".into(),
        }
    }

    #[test]
    fn survives_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/ledger.sqlite3");
        let mut ledger = UploadLedger::open(&path).unwrap();
        ledger
            .record_customer_post("Puskesmas Ubung", &CustomerPostId("10".into()))
            .unwrap();
        ledger.record_uploaded(&[photo("abc")]).unwrap();

        let reopened = UploadLedger::open(&path).unwrap();
        assert_eq!(
            reopened.customer_post("Puskesmas Ubung").unwrap(),
            Some(CustomerPostId("10".into()))
        );
        assert!(
            reopened
                .is_uploaded("Puskesmas Ubung", date(2026, 12, 17), "abc")
                .unwrap()
        );
        assert!(
            !reopened
                .is_uploaded("Puskesmas Ubung", date(2026, 12, 18), "abc")
                .unwrap()
        );
        assert!(
            !reopened
                .is_uploaded("RS Sanglah", date(2026, 12, 17), "abc")
                .unwrap()
        );
        assert!(
            !reopened
                .is_uploaded("Puskesmas Ubung", date(2026, 12, 17), "abd")
                .unwrap()
        );
    }

    #[test]
    fn supplier_history_is_independent_from_customer_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.sqlite3");
        let mut ledger = UploadLedger::open(&path).unwrap();
        ledger
            .record_customer_post("Puskesmas Ubung", &CustomerPostId("10".into()))
            .unwrap();
        ledger
            .record_supplier_post("Puskesmas Ubung", &CustomerPostId("20".into()))
            .unwrap();
        ledger.record_uploaded(&[photo("same-hash")]).unwrap();
        ledger
            .record_uploaded_in(UploadNamespace::Supplier, &[photo("same-hash")])
            .unwrap();
        assert!(
            ledger
                .is_uploaded("Puskesmas Ubung", date(2026, 12, 17), "same-hash")
                .unwrap()
        );
        assert!(
            ledger
                .is_uploaded_in(
                    UploadNamespace::Supplier,
                    "Puskesmas Ubung",
                    date(2026, 12, 17),
                    "same-hash"
                )
                .unwrap()
        );
        assert_eq!(
            ledger.supplier_post("Puskesmas Ubung").unwrap(),
            Some(CustomerPostId("20".into()))
        );
    }

    #[test]
    fn lists_a_deliverys_uploaded_photos_in_upload_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut ledger = UploadLedger::open(&dir.path().join("ledger.sqlite3")).unwrap();
        ledger
            .record_customer_post("Puskesmas Ubung", &CustomerPostId("10".into()))
            .unwrap();
        let mut second = photo("def");
        second.attachment_id = AttachmentId("13".into());
        second.local_path = "Puskesmas Ubung/2026-12-17/b.jpg".into();
        let mut other_day = photo("ghi");
        other_day.delivery_date = date(2026, 12, 18);
        ledger
            .record_uploaded(&[photo("abc"), second, other_day])
            .unwrap();
        ledger
            .record_uploaded_in(UploadNamespace::Supplier, &[photo("abc")])
            .unwrap();

        let listed = ledger
            .delivery_photos(
                UploadNamespace::Customer,
                "Puskesmas Ubung",
                date(2026, 12, 17),
            )
            .unwrap();
        let ids: Vec<_> = listed.iter().map(|p| p.attachment_id.0.as_str()).collect();
        assert_eq!(ids, ["12", "13"]);
        assert_eq!(listed[0].message_id, MessageId("11".into()));
        assert_eq!(listed[0].post_id, Some(CustomerPostId("10".into())));
        assert_eq!(listed[1].file_name, "b.jpg");
    }

    #[test]
    fn a_corrupt_ledger_is_an_error_not_an_empty_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.sqlite3");
        fs::write(&path, b"{ not a database").unwrap();
        assert!(UploadLedger::open(&path).is_err());
    }
}
