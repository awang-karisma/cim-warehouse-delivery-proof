//! The upload ledger: what has been uploaded, kept as a small JSON file in
//! the app's data folder (never in the Proof Folder). A photo is Pending when
//! its (Customer, Delivery Date, content hash) has no entry, which covers
//! restarts, renames and duplicate copies. The engine records a photo only
//! after Discord confirmed its message, so a crash can at worst re-upload.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::proof_forum::{AttachmentId, CustomerPostId, MessageId};

const FORMAT_VERSION: u32 = 1;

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

#[derive(Default, Serialize, Deserialize)]
struct LedgerFile {
    version: u32,
    /// Customer name → Customer Post id.
    customer_posts: BTreeMap<String, String>,
    uploaded_photos: Vec<PhotoEntry>,
}

#[derive(Clone, Serialize, Deserialize)]
struct PhotoEntry {
    customer: String,
    /// `YYYY-MM-DD`.
    delivery_date: String,
    /// SHA-256 of the original file, lowercase hex.
    content_hash: String,
    message_id: String,
    attachment_id: String,
    local_path: PathBuf,
}

pub struct UploadLedger {
    path: PathBuf,
    file: LedgerFile,
}

impl UploadLedger {
    /// Opens the ledger at `path`; a missing file is an empty ledger.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => LedgerFile {
                version: FORMAT_VERSION,
                ..LedgerFile::default()
            },
            Err(e) => return Err(e),
        };
        Ok(Self {
            path: path.to_owned(),
            file,
        })
    }

    pub fn customer_post(&self, customer: &str) -> Option<CustomerPostId> {
        self.file
            .customer_posts
            .get(customer)
            .cloned()
            .map(CustomerPostId)
    }

    /// Remembers the Customer Post of `customer`, and saves.
    pub fn record_customer_post(
        &mut self,
        customer: &str,
        post: &CustomerPostId,
    ) -> io::Result<()> {
        self.file
            .customer_posts
            .insert(customer.to_owned(), post.0.clone());
        self.save()
    }

    pub fn is_uploaded(&self, customer: &str, delivery_date: Date, content_hash: &str) -> bool {
        let date = delivery_date.to_string();
        self.file.uploaded_photos.iter().any(|p| {
            p.customer == customer && p.delivery_date == date && p.content_hash == content_hash
        })
    }

    /// Records photos Discord has confirmed, and saves.
    pub fn record_uploaded(&mut self, photos: &[UploadedPhoto]) -> io::Result<()> {
        self.file
            .uploaded_photos
            .extend(photos.iter().map(|p| PhotoEntry {
                customer: p.customer.clone(),
                delivery_date: p.delivery_date.to_string(),
                content_hash: p.content_hash.clone(),
                message_id: p.message_id.0.clone(),
                attachment_id: p.attachment_id.0.clone(),
                local_path: p.local_path.clone(),
            }));
        self.save()
    }

    /// Writes a temporary file and renames it over the ledger, so a crash
    /// never leaves a half-written ledger.
    fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(&self.file).map_err(io::Error::other)?;
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(".tmp");
        fs::write(&temporary, bytes)?;
        fs::rename(&temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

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
        let path = dir.path().join("nested/upload-ledger.json");
        let mut ledger = UploadLedger::open(&path).unwrap();
        ledger
            .record_customer_post("Puskesmas Ubung", &CustomerPostId("10".into()))
            .unwrap();
        ledger.record_uploaded(&[photo("abc")]).unwrap();

        let reopened = UploadLedger::open(&path).unwrap();
        assert_eq!(
            reopened.customer_post("Puskesmas Ubung"),
            Some(CustomerPostId("10".into()))
        );
        assert!(reopened.is_uploaded("Puskesmas Ubung", date(2026, 12, 17), "abc"));
        assert!(!reopened.is_uploaded("Puskesmas Ubung", date(2026, 12, 18), "abc"));
        assert!(!reopened.is_uploaded("RS Sanglah", date(2026, 12, 17), "abc"));
        assert!(!reopened.is_uploaded("Puskesmas Ubung", date(2026, 12, 17), "abd"));
    }

    #[test]
    fn a_corrupt_ledger_is_an_error_not_an_empty_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("upload-ledger.json");
        fs::write(&path, b"{ not json").unwrap();
        assert!(UploadLedger::open(&path).is_err());
    }
}
