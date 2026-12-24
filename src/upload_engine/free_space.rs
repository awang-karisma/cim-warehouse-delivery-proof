//! Verify and free space for one Delivery (ADR 0002: Discord is the archive,
//! local files are staging).
//!
//! Both check, through the Proof Forum port, that each uploaded photo's
//! message still exists in its Customer (or Supplier) Post and still holds
//! the photo's attachment. A photo whose copy is gone becomes a Pending
//! Photo again (its ledger entries are forgotten), so the next upload pass
//! re-archives it from the local copy. Neither ever deletes or edits anything
//! in Discord: the port has no such operation.
//!
//! Free space then deletes only the verified local originals, and only after
//! re-reading each one and finding the content hash the ledger recorded. It
//! deletes nothing but Proof Photo files directly inside the Delivery Folder,
//! removes the Delivery Folder only when nothing at all is left in it, and the
//! Customer folder only when nothing at all is left in that. A Customer folder
//! keeps its identity marker (`.metadata`, see `customer_identity`), so a
//! linked Customer's folder is never removed: the next Delivery for that
//! Customer goes into the same linked folder, staff keep seeing its name, and
//! no "missing folder" warning appears.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::{DeliveryKey, EngineError, IdentityProblem, UploadEngine, plural};
use crate::notice::{Notice, keys};
use crate::proof_folder::DeliveryFolder;
use crate::proof_forum::{CustomerPostId, FetchedMessage, MessageId};
use crate::upload_ledger::{UploadLedger, UploadNamespace};

/// What freeing space on a Delivery would delete, before anything is checked
/// in Discord: the photos the ledger records as uploaded, and their size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeSpacePreview {
    pub photos: usize,
    pub bytes: u64,
}

/// What freeing space on a Delivery did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeSpaceReport {
    pub deleted_photos: usize,
    pub freed_bytes: u64,
    /// Photos left in place, and why.
    pub kept: Vec<KeptPhoto>,
    pub delivery_folder_removed: bool,
    pub customer_folder_removed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPhoto {
    pub path: PathBuf,
    pub reason: KeptReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptReason {
    /// Not uploaded yet.
    Pending,
    /// Its Discord copy is gone; it is Pending again and will be re-uploaded.
    MissingInDiscord,
    /// The ledger knows no post to check it in.
    Unverifiable,
    /// The file changed after it was checked.
    Changed,
    /// The file could not be deleted (in use, read-only, not a plain file).
    NotDeleted,
}

/// What verifying a Delivery found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifyReport {
    /// Photos whose Discord copy exists.
    pub verified: usize,
    /// Photos whose Discord copy is gone, now Pending again.
    pub missing: usize,
    /// Uploaded photos the ledger knows no post for, left as they are.
    pub unverifiable: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Check {
    Pending,
    Verified,
    /// Gone from Discord; the ledger entries to forget.
    Missing(Vec<i64>),
    Unverifiable,
}

struct CheckedPhoto {
    path: PathBuf,
    content_hash: String,
    size: u64,
    check: Check,
}

impl UploadEngine {
    /// Counts the uploaded photos of a Delivery and their size, for the
    /// confirmation. Reads only local files and the ledger.
    pub fn free_space_preview(&self, key: &DeliveryKey) -> Result<FreeSpacePreview, EngineError> {
        let ledger = self.open_ledger()?;
        let folder = self.delivery_folder(key)?;
        let mut preview = FreeSpacePreview {
            photos: 0,
            bytes: 0,
        };
        for photo in read_photos(&folder)? {
            if ledger
                .is_uploaded_in(
                    self.namespace,
                    &folder.customer,
                    folder.delivery_date,
                    &photo.content_hash,
                )
                .map_err(|e| self.ledger_error(&e))?
            {
                preview.photos += 1;
                preview.bytes += photo.size;
            }
        }
        Ok(preview)
    }

    /// Checks every uploaded photo of a Delivery in Discord and turns those
    /// whose copy is gone back into Pending Photos.
    pub fn verify(&self, key: &DeliveryKey) -> Result<VerifyReport, EngineError> {
        let _one_pass = self.pass.lock().unwrap_or_else(|e| e.into_inner());
        let mut ledger = self.open_ledger()?;
        let (_, photos) = self.check_delivery(&mut ledger, key)?;
        let count = |wanted: fn(&Check) -> bool| photos.iter().filter(|p| wanted(&p.check)).count();
        let report = VerifyReport {
            verified: count(|c| *c == Check::Verified),
            missing: count(|c| matches!(c, Check::Missing(_))),
            unverifiable: count(|c| *c == Check::Unverifiable),
        };
        log::info!(
            "verified {:?} {}: {} present, {} missing",
            key.customer,
            key.delivery_date,
            plural(report.verified, "photo"),
            plural(report.missing, "photo")
        );
        Ok(report)
    }

    /// Verifies the Delivery like [`Self::verify`], then deletes the local
    /// originals of the verified photos and the folders left empty. A Discord
    /// error stops it before anything is deleted.
    pub fn free_space(&self, key: &DeliveryKey) -> Result<FreeSpaceReport, EngineError> {
        let _one_pass = self.pass.lock().unwrap_or_else(|e| e.into_inner());
        let mut ledger = self.open_ledger()?;
        let (folder, photos) = self.check_delivery(&mut ledger, key)?;
        let mut report = FreeSpaceReport {
            deleted_photos: 0,
            freed_bytes: 0,
            kept: Vec::new(),
            delivery_folder_removed: false,
            customer_folder_removed: false,
        };
        let real_folders = self.is_real_delivery_folder(&folder);
        for photo in photos {
            let reason = match photo.check {
                Check::Pending => Some(KeptReason::Pending),
                Check::Missing(_) => Some(KeptReason::MissingInDiscord),
                Check::Unverifiable => Some(KeptReason::Unverifiable),
                Check::Verified if !real_folders => Some(KeptReason::NotDeleted),
                Check::Verified => delete_unchanged(&folder, &photo).err(),
            };
            match reason {
                Some(reason) => report.kept.push(KeptPhoto {
                    path: photo.path,
                    reason,
                }),
                None => {
                    report.deleted_photos += 1;
                    report.freed_bytes += photo.size;
                }
            }
        }
        if real_folders {
            report.delivery_folder_removed = remove_if_empty(&folder.path);
            report.customer_folder_removed = report.delivery_folder_removed
                && remove_if_empty(&self.proof_folder.join(&folder.customer));
        }
        log::info!(
            "freed space on {:?} {}: deleted {} ({} bytes), kept {}",
            key.customer,
            key.delivery_date,
            plural(report.deleted_photos, "photo"),
            report.freed_bytes,
            plural(report.kept.len(), "photo")
        );
        Ok(report)
    }

    /// Checks each photo of the Delivery in Discord and forgets the ledger
    /// entries of those whose copy is gone.
    fn check_delivery(
        &self,
        ledger: &mut UploadLedger,
        key: &DeliveryKey,
    ) -> Result<(DeliveryFolder, Vec<CheckedPhoto>), EngineError> {
        self.require_clear_identity(ledger, key)?;
        let folder = self.delivery_folder(key)?;
        let mut messages: HashMap<(CustomerPostId, MessageId), Option<FetchedMessage>> =
            HashMap::new();
        let mut checked = Vec::new();
        for photo in read_photos(&folder)? {
            let records = ledger
                .upload_records_in(
                    self.namespace,
                    &folder.customer,
                    folder.delivery_date,
                    &photo.content_hash,
                )
                .map_err(|e| self.ledger_error(&e))?;
            let mut check = if records.is_empty() {
                Check::Pending
            } else {
                Check::Missing(Vec::new())
            };
            for record in &records {
                let Some(post) = &record.post else {
                    check = Check::Unverifiable;
                    continue;
                };
                let id = (post.clone(), record.message_id.clone());
                let message = match messages.get(&id) {
                    Some(message) => message,
                    None => {
                        let fetched = self.forum.fetch_message(post, &record.message_id)?;
                        messages.entry(id).or_insert(fetched)
                    }
                };
                if message.as_ref().is_some_and(|message| {
                    message
                        .attachments
                        .iter()
                        .any(|attachment| attachment.id == record.attachment_id)
                }) {
                    check = Check::Verified;
                    break;
                }
                if let Check::Missing(entries) = &mut check {
                    entries.push(record.entry);
                }
            }
            checked.push(CheckedPhoto {
                path: photo.path,
                content_hash: photo.content_hash,
                size: photo.size,
                check,
            });
        }
        let mut forget: Vec<i64> = Vec::new();
        for photo in &checked {
            if let Check::Missing(entries) = &photo.check {
                for entry in entries {
                    if !forget.contains(entry) {
                        forget.push(*entry);
                    }
                }
            }
        }
        if !forget.is_empty() {
            ledger
                .forget_uploads(&forget)
                .map_err(|e| self.ledger_error(&e))?;
            log::warn!(
                "{:?} {}: {} missing in Discord, pending again",
                key.customer,
                key.delivery_date,
                plural(forget.len(), "uploaded photo")
            );
        }
        Ok((folder, checked))
    }

    /// The ledger's link between a Customer folder and its Customer Post is
    /// what says where to look; while it needs staff attention, nothing is
    /// checked or deleted.
    fn require_clear_identity(
        &self,
        ledger: &UploadLedger,
        key: &DeliveryKey,
    ) -> Result<(), EngineError> {
        if self.namespace != UploadNamespace::Customer {
            return Ok(());
        }
        let customers = self.scan_folders()?.customers;
        let warnings = ledger
            .reconcile_customers(&self.proof_folder, &customers)
            .map_err(|e| self.ledger_error(&e))?;
        if warnings.iter().any(|warning| {
            warning.customer == key.customer
                && !matches!(warning.problem, IdentityProblem::Renamed { kept: true, .. })
        }) {
            return Err(Notice::new("error-customer-identity").into());
        }
        Ok(())
    }

    fn delivery_folder(&self, key: &DeliveryKey) -> Result<DeliveryFolder, EngineError> {
        self.scan_folders()?
            .deliveries
            .into_iter()
            .find(|folder| {
                folder.customer == key.customer && folder.delivery_date == key.delivery_date
            })
            .ok_or_else(|| {
                Notice::new(keys::ERROR_DELIVERY_GONE)
                    .arg("customer", &key.customer)
                    .arg("date", key.delivery_date)
                    .into()
            })
    }

    /// `<Proof Folder>/<Customer>/<YYYY-MM-DD>`, both real directories (not
    /// links to somewhere else), so deleting in it stays inside it.
    fn is_real_delivery_folder(&self, folder: &DeliveryFolder) -> bool {
        let customer = self.proof_folder.join(&folder.customer);
        let expected = customer.join(folder.delivery_date.to_string());
        let real_dir = |path: &Path| {
            fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
        };
        folder.path == expected && real_dir(&customer) && real_dir(&expected)
    }
}

struct LocalPhoto {
    path: PathBuf,
    content_hash: String,
    size: u64,
}

fn read_photos(folder: &DeliveryFolder) -> Result<Vec<LocalPhoto>, EngineError> {
    folder
        .photos
        .iter()
        .map(|path| {
            let bytes = fs::read(path)
                .map_err(|e| EngineError::io(keys::ERROR_PHOTO_UNREADABLE, path, &e))?;
            Ok(LocalPhoto {
                path: path.clone(),
                content_hash: content_hash(&bytes),
                size: bytes.len() as u64,
            })
        })
        .collect()
}

fn content_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Deletes a verified photo, only if it is a plain file directly inside the
/// Delivery Folder and still has the content hash that was verified.
fn delete_unchanged(folder: &DeliveryFolder, photo: &CheckedPhoto) -> Result<(), KeptReason> {
    if photo.path.parent() != Some(folder.path.as_path())
        || !fs::symlink_metadata(&photo.path).is_ok_and(|m| m.file_type().is_file())
    {
        return Err(KeptReason::NotDeleted);
    }
    match fs::read(&photo.path) {
        Ok(bytes) if content_hash(&bytes) == photo.content_hash => {}
        _ => return Err(KeptReason::Changed),
    }
    fs::remove_file(&photo.path).map_err(|error| {
        log::warn!("could not delete {}: {error}", photo.path.display());
        KeptReason::NotDeleted
    })
}

/// Removes `dir` only if nothing at all is in it, hidden files included.
fn remove_if_empty(dir: &Path) -> bool {
    let empty = fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none());
    empty && fs::remove_dir(dir).is_ok()
}
