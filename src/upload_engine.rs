//! The upload engine: the core's single public entry point. The window calls
//! only this. It is built from the Proof Folder, a Proof Forum port, an
//! upload ledger location and a clock, and is blocking: run it off the UI
//! thread.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jiff::civil::Date;
use sha2::{Digest, Sha256};

use crate::clock::Clock;
pub use crate::folder_identity::{IdentityProblem, IdentityWarning};
use crate::indonesian_date;
use crate::notice::{Notice, keys};
use crate::photo_preparation::{self, PrepareError};
use crate::proof_folder::{self, DeliveryFolder};
pub use crate::proof_folder::{UnplacedPhoto, UnplacedReason};
use crate::proof_forum::{
    CustomerPost, CustomerPostId, PhotoAttachment, ProofForum, ProofForumError,
};
pub use crate::upload_ledger::{DeliveryDetails, KnownNames};
use crate::upload_ledger::{UploadLedger, UploadNamespace, UploadedPhoto};

mod free_space;
pub use free_space::{FreeSpacePreview, FreeSpaceReport, KeptPhoto, KeptReason, VerifyReport};

/// Names one Delivery: all deliveries to one Customer on one Delivery Date.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeliveryKey {
    pub customer: String,
    pub delivery_date: Date,
}

/// Why the engine stopped, as a message key with arguments for the window
/// to translate, and the Delivery it was uploading if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineError {
    notice: Notice,
    delivery: Option<DeliveryKey>,
}

impl EngineError {
    pub fn notice(&self) -> &Notice {
        &self.notice
    }

    /// The Delivery an upload pass was uploading when it stopped; `None` for
    /// a failure outside any one Delivery (settings, Proof Folder).
    pub fn delivery(&self) -> Option<&DeliveryKey> {
        self.delivery.as_ref()
    }

    /// Staff must fix this before uploads can work: the bot token, a
    /// permission, the Proof Forum, the settings, the Proof Folder or the
    /// upload ledger. Anything else (Discord unreachable, a photo still being
    /// copied) may simply work on the next pass.
    pub fn needs_staff(&self) -> bool {
        [
            keys::ERROR_UNAUTHORIZED,
            keys::ERROR_MISSING_PERMISSION,
            keys::ERROR_PROOF_FORUM_NOT_FOUND,
            keys::ERROR_PROOF_FOLDER_UNREADABLE,
            keys::ERROR_LEDGER,
            keys::ERROR_SETTINGS_MISSING,
            keys::ERROR_SETTINGS_INVALID,
            keys::ERROR_TOKEN_MISSING,
        ]
        .contains(&self.notice.key)
    }

    fn io(key: &'static str, path: &Path, error: &io::Error) -> Self {
        Notice::new(key)
            .arg("path", path.display())
            .arg("detail", error)
            .into()
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.notice.fmt(f)
    }
}

impl std::error::Error for EngineError {}

impl From<Notice> for EngineError {
    fn from(notice: Notice) -> Self {
        Self {
            notice,
            delivery: None,
        }
    }
}

impl From<ProofForumError> for EngineError {
    fn from(error: ProofForumError) -> Self {
        Self::from(match error {
            ProofForumError::Unauthorized => Notice::new(keys::ERROR_UNAUTHORIZED),
            ProofForumError::MissingPermission => Notice::new(keys::ERROR_MISSING_PERMISSION),
            ProofForumError::NotFound => Notice::new(keys::ERROR_PROOF_FORUM_NOT_FOUND),
            ProofForumError::Unavailable(detail) => {
                Notice::new(keys::ERROR_DISCORD_UNAVAILABLE).arg("detail", detail)
            }
            ProofForumError::Unexpected(detail) => {
                Notice::new(keys::ERROR_DISCORD_UNEXPECTED).arg("detail", detail)
            }
        })
    }
}

/// What one upload pass did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadPassReport {
    pub uploaded_photos: usize,
    /// Deliveries that had at least one photo uploaded.
    pub deliveries: usize,
    /// One message key per photo that couldn't be prepared for upload (a HEIC
    /// that fails to decode). Those photos stay Pending; the pass went on.
    pub photo_errors: Vec<Notice>,
}

impl UploadPassReport {
    /// The result line for the window.
    pub fn notice(&self) -> Notice {
        if !self.photo_errors.is_empty() {
            Notice::new(keys::UPLOAD_RESULT_WITH_FAILURES)
                .count("photos", self.uploaded_photos)
                .count("deliveries", self.deliveries)
                .count("failed", self.photo_errors.len())
        } else if self.uploaded_photos == 0 {
            Notice::new(keys::UPLOAD_RESULT_NOTHING_PENDING)
        } else {
            Notice::new(keys::UPLOAD_RESULT_UPLOADED)
                .count("photos", self.uploaded_photos)
                .count("deliveries", self.deliveries)
        }
    }
}

/// How far an upload pass has got: photos uploaded of the photos it found
/// pending, and the Delivery it is uploading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadProgress {
    pub done: usize,
    pub total: usize,
    pub delivery: Option<DeliveryKey>,
}

/// Lets automatic uploads hold back photos still being copied and follow a
/// pass's progress.
pub trait PassObserver {
    /// Whether `photo` has finished copying and may be uploaded.
    fn is_settled(&mut self, _photo: &Path) -> bool {
        true
    }

    /// Called as each Delivery starts uploading and once it is done.
    fn progress(&mut self, _progress: &UploadProgress) {}
}

/// "Upload now" without automatic uploads: every photo is taken as settled.
struct EveryPhotoSettled;

impl PassObserver for EveryPhotoSettled {}

/// The current picture of the Proof Folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofFolderScan {
    pub deliveries: Vec<DeliveryScan>,
    pub customer_names: Vec<String>,
    pub unplaced_photos: Vec<UnplacedPhoto>,
    pub customer_name_warnings: Vec<CustomerNameWarning>,
    pub identity_warnings: Vec<IdentityWarning>,
    pub identity_candidates: Vec<CustomerPost>,
    pub customer_name_warning_error: Option<EngineError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomerNameWarning {
    pub customer: String,
    pub existing_title: String,
}

/// Identity and similarity warnings without reading Proof Photo content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityAttentionScan {
    pub identity_warnings: Vec<IdentityWarning>,
    pub customer_name_warnings: Vec<CustomerNameWarning>,
    pub identity_candidates: Vec<CustomerPost>,
    pub customer_name_warning_error: Option<EngineError>,
}

/// An archive's folders and its Unplaced Photos, read without hashing photos
/// or asking Discord: what the Perlu Perhatian page needs beside
/// [`IdentityAttentionScan`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderAttention {
    /// The Customer (or Supplier) folder names, for relinking a missing
    /// folder's upload history.
    pub folders: Vec<String>,
    pub unplaced_photos: Vec<UnplacedPhoto>,
}

/// One Delivery: its Pending Photos and the photos already uploaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryScan {
    pub customer: String,
    pub delivery_date: Date,
    pub pending_photos: Vec<PathBuf>,
    pub uploaded_photos: Vec<PathBuf>,
    /// Opens the Customer Post in Discord; `None` until a photo of this
    /// Delivery has been uploaded.
    pub customer_post_url: Option<String>,
}

pub struct UploadEngine {
    proof_folder: PathBuf,
    forum: Arc<dyn ProofForum>,
    database_path: PathBuf,
    clock: Arc<dyn Clock>,
    namespace: UploadNamespace,
    /// Only one pass runs at a time.
    pass: Mutex<()>,
}

/// A Proof Photo with its content hash, read for one pass.
struct HashedPhoto {
    path: PathBuf,
    content_hash: String,
}

impl UploadEngine {
    pub fn new(
        proof_folder: impl Into<PathBuf>,
        forum: Arc<dyn ProofForum>,
        database_path: impl Into<PathBuf>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::new_in(
            UploadNamespace::Customer,
            proof_folder,
            forum,
            database_path,
            clock,
        )
    }

    pub fn new_supplier(
        supplier_folder: impl Into<PathBuf>,
        forum: Arc<dyn ProofForum>,
        database_path: impl Into<PathBuf>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::new_in(
            UploadNamespace::Supplier,
            supplier_folder,
            forum,
            database_path,
            clock,
        )
    }

    fn new_in(
        namespace: UploadNamespace,
        proof_folder: impl Into<PathBuf>,
        forum: Arc<dyn ProofForum>,
        database_path: impl Into<PathBuf>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            proof_folder: proof_folder.into(),
            forum,
            database_path: database_path.into(),
            clock,
            namespace,
            pass: Mutex::new(()),
        }
    }

    /// The folder this engine uploads from: the Proof Folder, or the
    /// Supplier folder for the Supplier engine.
    pub fn proof_folder(&self) -> &Path {
        &self.proof_folder
    }

    /// Current Deliveries and Unplaced Photos. Touches nothing in Discord.
    pub fn scan(&self) -> Result<ProofFolderScan, EngineError> {
        let ledger = self.open_ledger()?;
        let mut deliveries = Vec::new();
        let folder_scan = self.scan_folders()?;
        let customer_names = folder_scan.customers.clone();
        let attention = self.identity_attention_for(&ledger, &customer_names)?;
        for folder in folder_scan.deliveries {
            let (mut pending_photos, mut uploaded_photos) = (Vec::new(), Vec::new());
            for photo in hash_photos(&folder)? {
                if ledger
                    .is_uploaded_in(
                        self.namespace,
                        &folder.customer,
                        folder.delivery_date,
                        &photo.content_hash,
                    )
                    .map_err(|e| self.ledger_error(&e))?
                {
                    uploaded_photos.push(photo.path);
                } else {
                    pending_photos.push(photo.path);
                }
            }
            let archive_post = ledger
                .archive_post(self.namespace, &folder.customer)
                .map_err(|e| self.ledger_error(&e))?;
            let customer_post_url = archive_post
                .filter(|_| !uploaded_photos.is_empty())
                .map(|post| self.archive_post_url(&post));
            deliveries.push(DeliveryScan {
                customer: folder.customer,
                delivery_date: folder.delivery_date,
                pending_photos,
                uploaded_photos,
                customer_post_url,
            });
        }
        let IdentityAttentionScan {
            identity_warnings,
            customer_name_warnings,
            identity_candidates,
            customer_name_warning_error,
        } = attention;
        Ok(ProofFolderScan {
            deliveries,
            customer_names,
            unplaced_photos: folder_scan.unplaced_photos,
            customer_name_warnings,
            identity_warnings,
            identity_candidates,
            customer_name_warning_error,
        })
    }

    /// The folder names and Unplaced Photos, without hashing photos or
    /// touching Discord.
    pub fn scan_folder_attention(&self) -> Result<FolderAttention, EngineError> {
        let scan = self.scan_folders()?;
        Ok(FolderAttention {
            folders: scan.customers,
            unplaced_photos: scan.unplaced_photos,
        })
    }

    /// Checks folder links (Customer or Supplier) and, for Customers, name
    /// similarities, without hashing photos.
    pub fn scan_identity_attention(&self) -> Result<IdentityAttentionScan, EngineError> {
        let ledger = self.open_ledger()?;
        let customers = proof_folder::customer_names(&self.proof_folder).map_err(|e| {
            EngineError::io(keys::ERROR_PROOF_FOLDER_UNREADABLE, &self.proof_folder, &e)
        })?;
        self.identity_attention_for(&ledger, &customers)
    }

    fn identity_attention_for(
        &self,
        ledger: &UploadLedger,
        customers: &[String],
    ) -> Result<IdentityAttentionScan, EngineError> {
        let identity_warnings = self.reconcile(ledger, customers)?;
        let (warnings, identity_candidates, customer_name_warning_error) =
            self.customer_name_warnings(customers);
        let mut customer_name_warnings = Vec::new();
        for warning in warnings {
            if !identity_candidates
                .iter()
                .any(|post| post.title == warning.customer)
                && ledger
                    .customer_post(&warning.customer)
                    .map_err(|e| self.ledger_error(&e))?
                    .is_none()
                && !ledger
                    .approved_new_customer(&warning.customer, &warning.existing_title)
                    .map_err(|e| self.ledger_error(&e))?
            {
                customer_name_warnings.push(warning);
            }
        }
        Ok(IdentityAttentionScan {
            identity_warnings,
            customer_name_warnings,
            identity_candidates,
            customer_name_warning_error,
        })
    }

    /// Uploads every Pending Photo: per Delivery, into the Customer Post
    /// titled exactly with the Customer's name (found among active and
    /// archived posts, or created), as messages labelled with the Indonesian
    /// Delivery Date. HEIC/HEIF photos go up as upright JPEGs, converted on
    /// the calling thread; the ledger keeps the original's content hash. Each
    /// photo is recorded in the ledger only once Discord confirmed its
    /// message. A photo that can't be converted is reported in
    /// [`UploadPassReport::photo_errors`] and skipped; any other error stops
    /// the pass, naming the Delivery it was uploading. The pass, its uploads
    /// and its outcome are written to the log.
    pub fn upload_pass(&self) -> Result<UploadPassReport, EngineError> {
        self.upload_pass_observed(&mut EveryPhotoSettled)
    }

    /// [`upload_pass`](Self::upload_pass) that uploads only the photos
    /// `observer` says are settled, and tells it the pass's progress.
    pub fn upload_pass_observed(
        &self,
        observer: &mut dyn PassObserver,
    ) -> Result<UploadPassReport, EngineError> {
        let mut current = None;
        let result = self
            .run_pass(&mut current, observer)
            .map_err(|error| EngineError {
                delivery: current,
                ..error
            });
        if result.is_ok() {
            self.update_stale_labels();
        }
        match &result {
            Ok(report) => log::info!(
                "upload pass finished: {} from {}",
                plural(report.uploaded_photos, "photo"),
                plural(report.deliveries, "delivery")
            ),
            Err(error) if error.needs_staff() => log::error!("upload pass stopped: {error}"),
            Err(error) => log::warn!("upload pass stopped: {error}"),
        }
        result
    }

    /// The upload pass; keeps `current` on the Delivery being uploaded.
    fn run_pass(
        &self,
        current: &mut Option<DeliveryKey>,
        observer: &mut dyn PassObserver,
    ) -> Result<UploadPassReport, EngineError> {
        let _one_pass = self.pass.lock().unwrap_or_else(|e| e.into_inner());
        log::info!("upload pass started");
        let mut ledger = self.open_ledger()?;
        let folder_scan = self.scan_folders()?;
        let warnings = self.reconcile(&ledger, &folder_scan.customers)?;
        if warnings
            .iter()
            .any(|warning| !matches!(warning.problem, IdentityProblem::Renamed { kept: true, .. }))
        {
            return Err(self.identity_error());
        }
        let mut posts: Option<Vec<CustomerPost>> = None;
        let mut report = UploadPassReport {
            uploaded_photos: 0,
            deliveries: 0,
            photo_errors: Vec::new(),
        };
        let mut pending_deliveries = Vec::new();
        for mut folder in folder_scan.deliveries {
            *current = Some(DeliveryKey {
                customer: folder.customer.clone(),
                delivery_date: folder.delivery_date,
            });
            folder.photos.retain(|photo| observer.is_settled(photo));
            let mut pending: Vec<HashedPhoto> = Vec::new();
            for photo in hash_photos(&folder)? {
                let already_pending = pending.iter().any(|p| p.content_hash == photo.content_hash);
                if !already_pending
                    && !ledger
                        .is_uploaded_in(
                            self.namespace,
                            &folder.customer,
                            folder.delivery_date,
                            &photo.content_hash,
                        )
                        .map_err(|e| self.ledger_error(&e))?
                {
                    pending.push(photo);
                }
            }
            if !pending.is_empty() {
                pending_deliveries.push((folder, pending));
            }
        }
        let total = pending_deliveries.iter().map(|(_, p)| p.len()).sum();
        for (folder, pending) in pending_deliveries {
            *current = Some(DeliveryKey {
                customer: folder.customer.clone(),
                delivery_date: folder.delivery_date,
            });
            observer.progress(&UploadProgress {
                done: report.uploaded_photos,
                total,
                delivery: current.clone(),
            });
            let details = self.current_details(&ledger, &folder.customer, folder.delivery_date)?;
            let label = message_label(folder.delivery_date, &details);
            let mut post: Option<CustomerPostId> = None;
            let mut uploaded_any = false;
            let limits = self.forum.upload_limits();
            // Photos are prepared one at a time and posted as soon as the next
            // one wouldn't fit, so a big Delivery never sits in memory whole.
            let mut batch: Vec<(&HashedPhoto, PhotoAttachment)> = Vec::new();
            let mut batch_bytes = 0u64;
            for photo in &pending {
                let attachment = match photo_preparation::prepare(&photo.path, limits.max_bytes) {
                    Ok(attachment) => attachment,
                    Err(PrepareError::Unreadable(error)) => {
                        return Err(EngineError::io(
                            keys::ERROR_PHOTO_UNREADABLE,
                            &photo.path,
                            &error,
                        ));
                    }
                    Err(error) => {
                        report.photo_errors.push(
                            Notice::new(keys::ERROR_PHOTO_UNCONVERTIBLE)
                                .arg("path", photo.path.display())
                                .arg("detail", error),
                        );
                        continue;
                    }
                };
                let size = attachment.bytes.len() as u64;
                if !batch.is_empty()
                    && (batch.len() >= limits.max_attachments
                        || batch_bytes + size > limits.max_bytes)
                {
                    self.post_batch(
                        &folder,
                        &label,
                        &details,
                        &mut post,
                        &mut posts,
                        &mut ledger,
                        std::mem::take(&mut batch),
                        &mut report,
                    )?;
                    uploaded_any = true;
                    batch_bytes = 0;
                    observer.progress(&UploadProgress {
                        done: report.uploaded_photos,
                        total,
                        delivery: current.clone(),
                    });
                }
                batch_bytes += size;
                batch.push((photo, attachment));
            }
            if !batch.is_empty() {
                self.post_batch(
                    &folder,
                    &label,
                    &details,
                    &mut post,
                    &mut posts,
                    &mut ledger,
                    batch,
                    &mut report,
                )?;
                uploaded_any = true;
            }
            if uploaded_any {
                report.deliveries += 1;
            }
            observer.progress(&UploadProgress {
                done: report.uploaded_photos,
                total,
                delivery: current.clone(),
            });
        }
        Ok(report)
    }

    /// Posts one message of a Delivery and records its photos as uploaded.
    #[allow(clippy::too_many_arguments)]
    fn post_batch(
        &self,
        folder: &DeliveryFolder,
        label: &str,
        details: &DeliveryDetails,
        post: &mut Option<CustomerPostId>,
        posts: &mut Option<Vec<CustomerPost>>,
        ledger: &mut UploadLedger,
        batch: Vec<(&HashedPhoto, PhotoAttachment)>,
        report: &mut UploadPassReport,
    ) -> Result<(), EngineError> {
        let post = match post {
            Some(post) => post.clone(),
            None => {
                let customer_post = self.archive_post(&folder.customer, ledger, posts)?;
                *post = Some(customer_post.clone());
                customer_post
            }
        };
        let (prepared, attachments): (Vec<_>, Vec<_>) = batch.into_iter().unzip();
        let posted = self.forum.post_message(&post, label, &attachments)?;
        let uploaded: Vec<_> = prepared
            .iter()
            .zip(posted.attachment_ids)
            .map(|(photo, attachment_id)| UploadedPhoto {
                customer: folder.customer.clone(),
                delivery_date: folder.delivery_date,
                content_hash: photo.content_hash.clone(),
                message_id: posted.message_id.clone(),
                attachment_id,
                local_path: photo.path.clone(),
            })
            .collect();
        ledger
            .record_uploaded_in(self.namespace, &uploaded)
            .and_then(|()| ledger.record_message_details(&posted.message_id, details))
            .map_err(|error| self.ledger_error(&error))?;
        log::info!(
            "uploaded {} of {:?} {} as message {}",
            plural(uploaded.len(), "photo"),
            folder.customer,
            folder.delivery_date,
            posted.message_id.0
        );
        report.uploaded_photos += uploaded.len();
        Ok(())
    }

    /// The Responsible Staff and Courier of a Delivery. Supplier Receipts
    /// have neither.
    pub fn delivery_details(&self, key: &DeliveryKey) -> Result<DeliveryDetails, EngineError> {
        let ledger = self.open_ledger()?;
        self.current_details(&ledger, &key.customer, key.delivery_date)
    }

    /// Every name set on a Delivery before, for the name pickers.
    pub fn known_names(&self) -> Result<KnownNames, EngineError> {
        self.open_ledger()?
            .known_names()
            .map_err(|e| self.ledger_error(&e))
    }

    /// Sets a Delivery's Responsible Staff and Courier, trimmed (an empty
    /// name clears it), and edits the labels of the messages already posted
    /// for it. The names are kept even when Discord refuses an edit; the next
    /// upload pass edits what is left. Customer Deliveries only: a Supplier
    /// Receipt's labels stay the date alone.
    pub fn set_delivery_details(
        &self,
        key: &DeliveryKey,
        details: &DeliveryDetails,
    ) -> Result<(), EngineError> {
        if self.namespace != UploadNamespace::Customer {
            return Err(Notice::new(keys::ERROR_SUPPLIER_DETAILS).into());
        }
        let _one_pass = self.pass.lock().unwrap_or_else(|e| e.into_inner());
        let mut ledger = self.open_ledger()?;
        let details = details.normalized();
        ledger
            .set_delivery_details(&key.customer, key.delivery_date, &details)
            .map_err(|e| self.ledger_error(&e))?;
        log::info!(
            "set the names of {:?} {} to staff {:?}, courier {:?}",
            key.customer,
            key.delivery_date,
            details.responsible_staff,
            details.courier
        );
        self.update_labels(&ledger, key)
            .map_err(|error| EngineError {
                delivery: Some(key.clone()),
                ..error
            })
            .inspect_err(|error| log::warn!("label edit stopped: {error}"))
    }

    fn current_details(
        &self,
        ledger: &UploadLedger,
        customer: &str,
        date: Date,
    ) -> Result<DeliveryDetails, EngineError> {
        if self.namespace != UploadNamespace::Customer {
            return Ok(DeliveryDetails::default());
        }
        ledger
            .delivery_details(customer, date)
            .map_err(|e| self.ledger_error(&e))
    }

    /// Edits each message of the Delivery whose label shows other names than
    /// the current ones. A message deleted in Discord is left alone.
    fn update_labels(&self, ledger: &UploadLedger, key: &DeliveryKey) -> Result<(), EngineError> {
        let details = self.current_details(ledger, &key.customer, key.delivery_date)?;
        let label = message_label(key.delivery_date, &details);
        let messages = ledger
            .delivery_messages(&key.customer, key.delivery_date)
            .map_err(|e| self.ledger_error(&e))?;
        for message in messages.into_iter().filter(|m| m.shown != details) {
            let edited = self
                .forum
                .edit_message(&message.post, &message.message, &label)?;
            if edited.is_none() {
                log::warn!(
                    "message {} of {:?} {} is gone from Discord; its label was not edited",
                    message.message.0,
                    key.customer,
                    key.delivery_date
                );
            } else {
                log::info!(
                    "edited the label of message {} of {:?} {}",
                    message.message.0,
                    key.customer,
                    key.delivery_date
                );
            }
            ledger
                .record_message_details(&message.message, &details)
                .map_err(|e| self.ledger_error(&e))?;
        }
        Ok(())
    }

    /// After a pass: edits the labels an earlier name change could not, as
    /// far as Discord lets it. Failures are logged and tried again next pass.
    fn update_stale_labels(&self) {
        if self.namespace != UploadNamespace::Customer {
            return;
        }
        let _one_pass = self.pass.lock().unwrap_or_else(|e| e.into_inner());
        let result = self.open_ledger().and_then(|ledger| {
            let stale = ledger
                .deliveries_with_stale_labels()
                .map_err(|e| self.ledger_error(&e))?;
            for (customer, delivery_date) in stale {
                let key = DeliveryKey {
                    customer,
                    delivery_date,
                };
                self.update_labels(&ledger, &key)?;
            }
            Ok(())
        });
        if let Err(error) = result {
            log::warn!("label edits stopped, retried next pass: {error}");
        }
    }

    /// Resolves an archive post by exact title, creating it only when absent.
    fn archive_post(
        &self,
        name: &str,
        ledger: &mut UploadLedger,
        posts: &mut Option<Vec<CustomerPost>>,
    ) -> Result<CustomerPostId, EngineError> {
        if let Some(post) = ledger
            .archive_post(self.namespace, name)
            .map_err(|e| self.ledger_error(&e))?
        {
            return Ok(post);
        }
        if posts.is_none() {
            *posts = Some(match self.namespace {
                UploadNamespace::Customer => self.forum.list_customer_posts()?,
                UploadNamespace::Supplier => self.forum.list_supplier_posts()?,
            });
        }
        let listed = posts.get_or_insert_default();
        let found = listed
            .iter()
            .filter(|p| p.title == name)
            .min_by_key(|p| (p.id.0.len(), p.id.0.clone()))
            .cloned();
        let post = match found {
            Some(post) => post,
            None => {
                if self.namespace == UploadNamespace::Customer {
                    for similar in listed
                        .iter()
                        .filter(|post| normalize_customer(&post.title) == normalize_customer(name))
                    {
                        if !ledger
                            .approved_new_customer(name, &similar.title)
                            .map_err(|e| self.ledger_error(&e))?
                        {
                            return Err(self.identity_error());
                        }
                    }
                }
                match self.namespace {
                    UploadNamespace::Customer => self.forum.create_customer_post(name, name)?,
                    UploadNamespace::Supplier => self.forum.create_supplier_post(name, name)?,
                }
            }
        };
        ledger
            .record_archive_post(self.namespace, name, &post.id)
            .map_err(|e| self.ledger_error(&e))?;
        ledger
            .remember_link(self.namespace, &self.proof_folder, name, &post.id)
            .map_err(|e| self.ledger_error(&e))?;
        Ok(post.id)
    }

    fn archive_post_url(&self, post: &CustomerPostId) -> String {
        match self.namespace {
            UploadNamespace::Customer => self.forum.customer_post_url(post),
            UploadNamespace::Supplier => self.forum.supplier_post_url(post),
        }
    }

    /// Explicitly links a similar existing Post or approves a new Customer.
    pub fn decide_similar_customer(
        &self,
        customer: &str,
        post: Option<&CustomerPostId>,
    ) -> Result<(), EngineError> {
        if self.namespace != UploadNamespace::Customer {
            return Err(self.identity_error());
        }
        let ledger = self.open_ledger()?;
        let folders = self.scan_folders()?;
        let warnings = self.reconcile(&ledger, &folders.customers)?;
        if !folders.customers.iter().any(|name| name == customer)
            || warnings.iter().any(|warning| warning.customer == customer)
            || ledger
                .customer_post(customer)
                .map_err(|e| self.ledger_error(&e))?
                .is_some()
        {
            return Err(self.identity_error());
        }
        let posts = self.forum.list_customer_posts()?;
        let similar = posts
            .iter()
            .filter(|candidate| {
                candidate.title != customer
                    && normalize_customer(&candidate.title) == normalize_customer(customer)
            })
            .collect::<Vec<_>>();
        if similar.is_empty()
            || post.is_some_and(|id| !similar.iter().any(|candidate| &candidate.id == id))
        {
            return Err(self.identity_error());
        }
        if let Some(post) = post {
            ledger
                .resolve_identity(self.namespace, &self.proof_folder, customer, post, None)
                .map_err(|e| self.ledger_error(&e))
        } else {
            for candidate in similar {
                ledger
                    .approve_new_customer(customer, &candidate.title)
                    .map_err(|e| self.ledger_error(&e))?;
            }
            Ok(())
        }
    }

    /// Resolves a detected linked-folder rename after a staff decision:
    /// retitles the Customer (or Supplier) Post in Discord, or keeps the
    /// Discord name.
    pub fn decide_customer_rename(
        &self,
        customer: &str,
        update_discord: bool,
    ) -> Result<(), EngineError> {
        let ledger = self.open_ledger()?;
        let folders = self.scan_folders()?;
        let warnings = self.reconcile(&ledger, &folders.customers)?;
        let old_name = warnings
            .iter()
            .find_map(|warning| {
                if warning.customer == customer
                    && let IdentityProblem::Renamed { old_name, .. } = &warning.problem
                {
                    Some(old_name.as_str())
                } else {
                    None
                }
            })
            .ok_or_else(|| self.identity_error())?;
        if warnings.iter().any(|warning| {
            warning.customer == customer
                && !matches!(warning.problem, IdentityProblem::Renamed { .. })
        }) {
            return Err(self.identity_error());
        }
        if update_discord {
            let post = ledger
                .archive_post(self.namespace, customer)
                .map_err(|e| self.ledger_error(&e))?
                .ok_or_else(|| self.identity_error())?;
            match self.namespace {
                UploadNamespace::Customer => self.forum.rename_customer_post(&post, customer)?,
                UploadNamespace::Supplier => self.forum.rename_supplier_post(&post, customer)?,
            }
        }
        ledger
            .decide_rename(
                self.namespace,
                &self.proof_folder,
                customer,
                old_name,
                !update_discord,
            )
            .map_err(|e| self.ledger_error(&e))
    }

    /// Restores the marker of a known Customer (or Supplier) folder from
    /// local identity state.
    pub fn restore_customer_marker(&self, customer: &str) -> Result<(), EngineError> {
        let ledger = self.open_ledger()?;
        let folders = self.scan_folders()?;
        let warnings = self.reconcile(&ledger, &folders.customers)?;
        if !warnings
            .iter()
            .any(|warning| warning.customer == customer && warning.can_restore)
        {
            return Err(self.identity_error());
        }
        ledger
            .restore_marker(self.namespace, &self.proof_folder, customer)
            .map_err(|e| self.ledger_error(&e))
    }

    /// Explicitly associates a folder with a selected existing Customer (or
    /// Supplier) Post.
    pub fn resolve_customer_identity(
        &self,
        customer: &str,
        post: &CustomerPostId,
    ) -> Result<(), EngineError> {
        self.resolve_identity(customer, post, None)
    }

    /// Assigns missing historical uploads to a selected folder and Customer Post.
    pub fn resolve_historical_identity(
        &self,
        historical: &str,
        customer: &str,
        post: &CustomerPostId,
    ) -> Result<(), EngineError> {
        self.resolve_identity(customer, post, Some(historical))
    }

    fn resolve_identity(
        &self,
        customer: &str,
        post: &CustomerPostId,
        historical: Option<&str>,
    ) -> Result<(), EngineError> {
        let folders = self.scan_folders()?;
        let ledger = self.open_ledger()?;
        let warnings = self.reconcile(&ledger, &folders.customers)?;
        let target_warning = warnings.iter().any(|warning| {
            warning.customer == customer
                && matches!(
                    warning.problem,
                    IdentityProblem::AmbiguousHistory
                        | IdentityProblem::UnresolvedCustomer
                        | IdentityProblem::UnknownPost
                )
        });
        let target_linked = historical.is_some()
            && !warnings.iter().any(|w| w.customer == customer)
            && ledger
                .archive_post(self.namespace, customer)
                .map_err(|e| self.ledger_error(&e))?
                .as_ref()
                == Some(post);
        let historical_missing = historical.is_none_or(|name| {
            warnings.iter().any(|warning| {
                warning.customer == name && warning.problem == IdentityProblem::MissingFolder
            })
        });
        if !folders.customers.iter().any(|name| name == customer)
            || !(target_warning || target_linked)
            || !historical_missing
            || !self
                .list_archive_posts()?
                .iter()
                .any(|candidate| &candidate.id == post)
        {
            return Err(self.identity_error());
        }
        ledger
            .resolve_identity(
                self.namespace,
                &self.proof_folder,
                customer,
                post,
                historical,
            )
            .map_err(|e| self.ledger_error(&e))
    }

    /// Acknowledges a missing historical folder without deleting its upload records.
    pub fn acknowledge_missing_customer(&self, customer: &str) -> Result<(), EngineError> {
        let folders = self.scan_folders()?;
        let ledger = self.open_ledger()?;
        let warnings = self.reconcile(&ledger, &folders.customers)?;
        if !warnings.iter().any(|warning| {
            warning.customer == customer && warning.problem == IdentityProblem::MissingFolder
        }) {
            return Err(self.identity_error());
        }
        ledger
            .acknowledge_missing(self.namespace, customer)
            .map_err(|e| self.ledger_error(&e))
    }

    /// Reconciles the folders' identity markers with this archive's links.
    fn reconcile(
        &self,
        ledger: &UploadLedger,
        names: &[String],
    ) -> Result<Vec<IdentityWarning>, EngineError> {
        ledger
            .reconcile_identity(self.namespace, &self.proof_folder, names)
            .map_err(|e| self.ledger_error(&e))
    }

    /// Staff must resolve this archive's identity notices first.
    fn identity_error(&self) -> EngineError {
        Notice::new(match self.namespace {
            UploadNamespace::Customer => "error-customer-identity",
            UploadNamespace::Supplier => "error-supplier-identity",
        })
        .into()
    }

    /// Every post of this archive's forum, active and archived.
    fn list_archive_posts(&self) -> Result<Vec<CustomerPost>, EngineError> {
        Ok(match self.namespace {
            UploadNamespace::Customer => self.forum.list_customer_posts()?,
            UploadNamespace::Supplier => self.forum.list_supplier_posts()?,
        })
    }

    fn scan_folders(&self) -> Result<proof_folder::FolderScan, EngineError> {
        proof_folder::scan(&self.proof_folder, self.clock.today()).map_err(|e| {
            EngineError::io(keys::ERROR_PROOF_FOLDER_UNREADABLE, &self.proof_folder, &e)
        })
    }

    fn customer_name_warnings(
        &self,
        customers: &[String],
    ) -> (
        Vec<CustomerNameWarning>,
        Vec<CustomerPost>,
        Option<EngineError>,
    ) {
        let customers: Vec<_> = customers.iter().map(String::as_str).collect();
        let posts = match self.list_archive_posts() {
            Ok(posts) => posts,
            Err(error) => return (Vec::new(), Vec::new(), Some(error)),
        };
        // Name-similarity warnings are a Customer rule; Supplier Posts are
        // only candidates for resolving identity notices.
        if self.namespace != UploadNamespace::Customer {
            return (Vec::new(), posts, None);
        }
        let mut warnings = Vec::new();
        for customer in customers {
            for post in &posts {
                if customer != post.title
                    && normalize_customer(customer) == normalize_customer(&post.title)
                {
                    warnings.push(CustomerNameWarning {
                        customer: customer.to_owned(),
                        existing_title: post.title.clone(),
                    });
                }
            }
        }
        warnings.sort_by(|a, b| {
            (&a.customer, &a.existing_title).cmp(&(&b.customer, &b.existing_title))
        });
        warnings.dedup();
        (warnings, posts, None)
    }

    /// The Delivery's uploaded Proof Photos as Discord holds them, for the
    /// gallery. Blocking, and touches nothing in the Proof Folder; see
    /// [`crate::gallery`].
    pub fn delivery_gallery(
        &self,
        key: &DeliveryKey,
        cache: &crate::gallery::ImageCache,
    ) -> Result<Vec<crate::gallery::GalleryPhoto>, EngineError> {
        let ledger = self.open_ledger()?;
        crate::gallery::load(
            self.forum.as_ref(),
            &ledger,
            cache,
            self.namespace,
            &key.customer,
            key.delivery_date,
        )
        .map_err(|error| match error {
            crate::gallery::GalleryError::Ledger(error) => self.ledger_error(&error),
            crate::gallery::GalleryError::Forum(error) => error.into(),
        })
    }

    fn open_ledger(&self) -> Result<UploadLedger, EngineError> {
        UploadLedger::open(&self.database_path).map_err(|e| self.ledger_error(&e))
    }

    fn ledger_error(&self, error: &io::Error) -> EngineError {
        EngineError::io(keys::ERROR_LEDGER, &self.database_path, error)
    }
}

fn hash_photos(folder: &DeliveryFolder) -> Result<Vec<HashedPhoto>, EngineError> {
    folder
        .photos
        .iter()
        .map(|path| {
            let bytes = fs::read(path)
                .map_err(|e| EngineError::io(keys::ERROR_PHOTO_UNREADABLE, path, &e))?;
            Ok(HashedPhoto {
                path: path.clone(),
                content_hash: format!("{:x}", Sha256::digest(&bytes)),
            })
        })
        .collect()
}

/// The label of a Delivery's messages: the Indonesian Delivery Date, then a
/// line for each name that is set. Always Indonesian, whatever the window's
/// language.
pub fn message_label(delivery_date: Date, details: &DeliveryDetails) -> String {
    let mut label = indonesian_date::format(delivery_date);
    if let Some(staff) = &details.responsible_staff {
        label.push_str("\nPenanggung jawab: ");
        label.push_str(staff);
    }
    if let Some(courier) = &details.courier {
        label.push_str("\nKurir: ");
        label.push_str(courier);
    }
    label
}

/// Case- and whitespace-insensitive Customer similarity key used for identity warnings.
pub fn normalize_customer(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// "1 photo", "3 photos", "1 delivery", "2 deliveries": English, for the log.
fn plural(count: usize, noun: &str) -> String {
    match (count, noun.strip_suffix('y')) {
        (1, _) => format!("1 {noun}"),
        (_, Some(stem)) => format!("{count} {stem}ies"),
        _ => format!("{count} {noun}s"),
    }
}
