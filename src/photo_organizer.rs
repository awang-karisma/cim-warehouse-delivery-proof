//! Application service for reviewing Proof Photos before organization.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::{Date, DateTime};
use same_file::Handle;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::proof_forum::{CustomerPostId, ProofForum};
use crate::upload_engine::normalize_customer;
use crate::upload_ledger::{UploadLedger, UploadNamespace};
use crate::{notice::Notice, proof_folder::is_photo, settings::Settings};

pub struct IntakeReview {
    /// Paths relative to the configured Photo Intake Folder, sorted by path.
    pub photos: Vec<PathBuf>,
    pub groups: Vec<PhotoReviewGroup>,
    pub duplicates: Vec<DuplicatePhoto>,
}

#[derive(Debug)]
pub struct PhotoReviewGroup {
    pub date: Option<Date>,
    pub photos: Vec<ReviewPhoto>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReviewPhoto {
    pub path: PathBuf,
    pub timestamp: Option<DateTime>,
    pub exif_timestamp: Option<DateTime>,
    pub warnings: Vec<PhotoWarning>,
    pub gps: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhotoWarning {
    MissingDate,
    MissingTime,
    MetadataConflict,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DuplicatePhoto {
    pub path: PathBuf,
    pub retained: PathBuf,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoldReason {
    MissingDate,
    MetadataConflict,
    UnknownCustomer,
    ManualHold,
}

#[derive(Debug)]
pub struct HeldPhoto {
    pub source: PathBuf,
    pub path: PathBuf,
    pub reason: HoldReason,
    pub moved: bool,
}

pub fn held_photos(ledger: &UploadLedger) -> io::Result<Vec<HeldPhoto>> {
    ledger
        .held_photo_rows()?
        .into_iter()
        .map(|(source, path, reason, moved)| {
            let reason = serde_json::from_str(&reason).map_err(io::Error::other)?;
            Ok(HeldPhoto {
                source: source.into(),
                path: path.into(),
                reason,
                moved,
            })
        })
        .collect()
}

#[derive(Serialize, Deserialize)]
pub struct PendingHold {
    pub photo: ReviewPhoto,
    pub reason: HoldReason,
}

/// An editable review. No files move until the session is confirmed.
#[derive(Serialize, Deserialize)]
pub struct OrganizationSession {
    pub groups: Vec<OrganizationGroup>,
    pub session_staff: Option<String>,
    pub customers: Vec<String>,
    #[serde(default)]
    pub duplicates: Vec<DuplicatePhoto>,
    #[serde(default)]
    pub held: Vec<PendingHold>,
    #[serde(default)]
    pub failures: Vec<MoveFailure>,
    #[serde(default)]
    created_customer_similarities: std::collections::HashMap<String, Vec<String>>,
    #[serde(default)]
    holding_root: Option<PathBuf>,
    #[serde(default)]
    held_hashes: std::collections::HashMap<PathBuf, String>,
    #[serde(default)]
    accepted_moves: std::collections::HashMap<PathBuf, AcceptedMove>,
    #[serde(default)]
    reviewed_dates: std::collections::HashMap<PathBuf, Date>,
    #[serde(default)]
    catalog_posts: Vec<CatalogPost>,
    #[serde(default)]
    selected_posts: std::collections::HashMap<String, String>,
    #[serde(default)]
    approved_posts: std::collections::HashMap<String, Vec<String>>,
    #[serde(default)]
    chosen_customers: std::collections::HashSet<String>,
    #[serde(default)]
    started_new_customers: std::collections::HashSet<String>,
}

#[derive(Serialize, Deserialize)]
struct AcceptedMove {
    destination: PathBuf,
    hash: String,
}

#[derive(Serialize, Deserialize)]
pub struct OrganizationGroup {
    pub date: Option<Date>,
    pub photos: Vec<ReviewPhoto>,
    pub customer: Option<String>,
    pub staff_override: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CatalogPost {
    pub id: String,
    pub title: String,
}

/// A service-owned snapshot of what confirmation will do and why it is blocked.
pub struct FinalReview<'a> {
    pub groups: Vec<FinalGroup<'a>>,
    pub duplicates: &'a [DuplicatePhoto],
    pub held: &'a [PendingHold],
    pub failures: &'a [MoveFailure],
    pub blockers: Vec<String>,
}

pub struct FinalGroup<'a> {
    pub customer: Option<&'a str>,
    pub date: Option<Date>,
    pub staff: Option<&'a str>,
    pub photos: &'a [ReviewPhoto],
    pub post_id: Option<String>,
}

pub struct Confirmation {
    pub moved: Vec<PathBuf>,
    pub duplicates: Vec<DuplicatePhoto>,
    pub failures: Vec<MoveFailure>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoveFailure {
    pub path: PathBuf,
    pub error: String,
}

/// Customer folders already in the Proof Folder, not provisional guesses.
pub fn known_customers(settings: &Settings) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(&settings.proof_folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut customers = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
            && !name.starts_with('.')
        {
            customers.push(name.to_owned());
        }
    }
    customers.sort();
    Ok(customers)
}

fn valid_customer(name: &str) -> bool {
    !name.trim().is_empty()
        && name.trim() == name
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
}

fn reject_redirected_ancestors(path: &Path) -> io::Result<()> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = PathBuf::new();
    for component in absolute.components() {
        if matches!(component, std::path::Component::ParentDir) {
            return Err(io::Error::other("Parent components are not allowed"));
        }
        current.push(component.as_os_str());
        // A Windows drive prefix is not a directory until the root follows.
        // A verbatim prefix (`\\?\C:`, from canonicalize) already counts as
        // rooted, but alone it names the volume device, not its root folder.
        if matches!(component, std::path::Component::Prefix(_)) || !current.has_root() {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(io::Error::other("Redirected directory"));
            }
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> io::Result<()> {
    match fs::create_dir(path) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error),
    }
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_symlink() || !kind.is_dir() {
        return Err(io::Error::other("Redirected or invalid directory"));
    }
    Ok(())
}

fn checked_source(intake: &Intake, relative: &Path) -> io::Result<PathBuf> {
    let mut path = intake.root.path.clone();
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return Err(io::Error::other("Invalid intake path"));
        };
        path.push(name);
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_symlink() {
            return Err(io::Error::other("Redirected intake path"));
        }
        if kind.is_dir()
            && intake
                .exclude(&path)
                .map_err(|notice| io::Error::other(notice.key))?
        {
            return Err(io::Error::other("Photo is inside a managed output folder"));
        }
    }
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(io::Error::other("Invalid intake photo"));
    }
    Ok(path)
}

fn checked_held_source(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    let mut path = root.to_owned();
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return Err(io::Error::other("Invalid held path"));
        };
        path.push(name);
        if fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Err(io::Error::other("Redirected held path"));
        }
    }
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(io::Error::other("Invalid held photo"));
    }
    Ok(path)
}

#[cfg(windows)]
fn check_customer_case(root: &Path, customer: &str) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str()
            && name != customer
            && name.to_lowercase() == customer.to_lowercase()
        {
            return Err(io::Error::other("Customer folder differs only by case"));
        }
    }
    Ok(())
}

fn move_without_clobber(source: &Path, destination: &Path) -> io::Result<()> {
    use std::io::Write;
    let mut source_file = fs::File::open(source)?;
    let mut destination_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let copied = io::copy(&mut source_file, &mut destination_file)
        .and_then(|_| destination_file.flush())
        .and_then(|_| destination_file.sync_all());
    drop(destination_file);
    if let Err(error) = copied.and_then(|_| fs::remove_file(source)) {
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    Ok(())
}

fn quarantine_destination(
    settings: &Settings,
    intake: &Intake,
    folder: Option<&Path>,
    relative: &Path,
) -> io::Result<PathBuf> {
    let folder = folder.ok_or_else(|| io::Error::other("Quarantine folder is not configured"))?;
    reject_redirected_ancestors(folder)?;
    fs::create_dir_all(folder)?;
    let current = Intake::new(settings, Directory::open(&intake.root.path)?)
        .map_err(|notice| io::Error::other(notice.key))?;
    current
        .check_boundaries()
        .map_err(|notice| io::Error::other(notice.key))?;
    let output = Directory::open(folder)?;
    if let (Some(duplicates), Some(holding)) = (&current.duplicates, &current.holding)
        && (duplicates
            .contains(holding)
            .map_err(|n| io::Error::other(n.key))?
            || holding
                .contains(duplicates)
                .map_err(|n| io::Error::other(n.key))?)
    {
        return Err(io::Error::other("Quarantine folders overlap"));
    }
    if let Some(proof) = &current.proof
        && (proof
            .contains(&output)
            .map_err(|n| io::Error::other(n.key))?
            || output
                .contains(proof)
                .map_err(|n| io::Error::other(n.key))?)
    {
        return Err(io::Error::other("Quarantine folder overlaps Proof Folder"));
    }
    for other in current.outputs() {
        if other.id != output.id
            && (other
                .contains(&output)
                .map_err(|n| io::Error::other(n.key))?
                || output
                    .contains(other)
                    .map_err(|n| io::Error::other(n.key))?)
        {
            return Err(io::Error::other("Quarantine folders overlap"));
        }
    }
    let destination = output.path.join(relative);
    let parent = destination
        .parent()
        .ok_or_else(|| io::Error::other("Invalid photo path"))?;
    reject_redirected_ancestors(parent)?;
    fs::create_dir_all(parent)?;
    reject_redirected_ancestors(parent)?;
    Ok(destination)
}

fn file_hash(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn destination_matches(path: &Path, hash: &str) -> io::Result<bool> {
    Ok(fs::symlink_metadata(path)?.file_type().is_file() && file_hash(path)? == hash)
}

fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    use std::io::Read;
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = ([0u8; 16384], [0u8; 16384]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..n])?;
        if left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

impl OrganizationSession {
    fn draft_key(settings: &Settings) -> Result<(String, String), String> {
        let intake = settings
            .photo_intake
            .intake_folder
            .as_ref()
            .ok_or("Photo Intake Folder is not configured")?;
        Ok((
            intake
                .to_str()
                .ok_or("Invalid Photo Intake Folder path")?
                .to_owned(),
            settings
                .proof_folder
                .to_str()
                .ok_or("Invalid Proof Folder path")?
                .to_owned(),
        ))
    }

    pub fn save_draft(&self, settings: &Settings, ledger: &UploadLedger) -> Result<(), String> {
        let (intake, proof) = Self::draft_key(settings)?;
        let state = serde_json::to_string(self).map_err(|error| error.to_string())?;
        ledger
            .save_organization_draft(&intake, &proof, &state)
            .map_err(|error| error.to_string())
    }

    pub fn load_draft(settings: &Settings, ledger: &UploadLedger) -> Result<Option<Self>, String> {
        let (intake, proof) = Self::draft_key(settings)?;
        ledger
            .organization_draft(&intake, &proof)
            .map_err(|error| error.to_string())?
            .map(|state| serde_json::from_str(&state).map_err(|error| error.to_string()))
            .transpose()
    }

    pub fn cancel_draft(settings: &Settings, ledger: &UploadLedger) -> Result<(), String> {
        let (intake, proof) = Self::draft_key(settings)?;
        ledger
            .delete_organization_draft(&intake, &proof)
            .map_err(|error| error.to_string())
    }
    pub fn new(mut review: IntakeReview, customers: Vec<String>) -> Self {
        let duplicates = review.duplicates;
        let duplicate_paths: std::collections::HashSet<_> =
            duplicates.iter().map(|duplicate| &duplicate.path).collect();
        for group in &mut review.groups {
            group
                .photos
                .retain(|photo| !duplicate_paths.contains(&photo.path));
        }
        review.groups.retain(|group| !group.photos.is_empty());
        Self {
            failures: Vec::new(),
            held: Vec::new(),
            duplicates,
            groups: review
                .groups
                .into_iter()
                .map(|group| OrganizationGroup {
                    date: group.date,
                    photos: group.photos,
                    customer: None,
                    staff_override: None,
                })
                .collect(),
            session_staff: None,
            customers,
            created_customer_similarities: Default::default(),
            holding_root: None,
            held_hashes: Default::default(),
            reviewed_dates: Default::default(),
            catalog_posts: Vec::new(),
            selected_posts: Default::default(),
            approved_posts: Default::default(),
            chosen_customers: Default::default(),
            started_new_customers: Default::default(),
            accepted_moves: Default::default(),
        }
    }

    /// Start a deliberate review of recorded, successfully held photos.
    pub fn from_held(
        settings: &Settings,
        ledger: &UploadLedger,
        selected: &[PathBuf],
    ) -> Result<Self, String> {
        if selected.is_empty() {
            return Err("Select at least one held photo".into());
        }
        let folder = settings
            .photo_intake
            .holding_folder
            .as_deref()
            .ok_or("Photo Holding Folder is not configured")?;
        reject_redirected_ancestors(folder).map_err(|e| e.to_string())?;
        let root = Directory::open(folder).map_err(|e| e.to_string())?.path;
        let records = held_photos(ledger).map_err(|e| e.to_string())?;
        let mut photos = Vec::new();
        let mut hashes = std::collections::HashMap::new();
        for path in selected {
            let record = records
                .iter()
                .find(|r| r.moved && &r.path == path)
                .ok_or("Unknown held photo")?;
            let relative = path
                .strip_prefix(&root)
                .map_err(|_| "Held photo is outside the configured folder")?
                .to_owned();
            let source = checked_held_source(&root, &relative).map_err(|e| e.to_string())?;
            let reason = serde_json::to_string(&record.reason).map_err(|e| e.to_string())?;
            let hash = ledger
                .held_photo_hash(
                    record.source.to_str().ok_or("Invalid source path")?,
                    path.to_str().ok_or("Invalid holding path")?,
                    &reason,
                )
                .map_err(|e| e.to_string())?
                .ok_or("Unknown held photo")?;
            if file_hash(&source).map_err(|e| e.to_string())? != hash {
                return Err("Held photo changed".into());
            }
            if hashes.insert(relative.clone(), hash).is_some() {
                return Err("Photo selected twice".into());
            }
            photos.push(relative);
        }
        photos.sort_unstable();
        let review = IntakeReview {
            groups: groups(&root, &photos, settings.photo_intake.rolling_gap_minutes),
            photos,
            duplicates: Vec::new(),
        };
        let mut session = Self::new(
            review,
            known_customers(settings).map_err(|e| e.to_string())?,
        );
        session.holding_root = Some(root);
        session.held_hashes = hashes;
        Ok(session)
    }

    pub fn split(&mut self, group: usize, at: usize) -> Result<(), String> {
        let original = self.groups.get_mut(group).ok_or("Unknown group")?;
        if at == 0 || at >= original.photos.len() {
            return Err("Split must leave photos in both groups".into());
        }
        let next = OrganizationGroup {
            date: original.date,
            photos: original.photos.split_off(at),
            customer: original.customer.clone(),
            staff_override: original.staff_override.clone(),
        };
        self.groups.insert(group + 1, next);
        Ok(())
    }

    pub fn merge(&mut self, group: usize) -> Result<(), String> {
        if group >= self.groups.len().saturating_sub(1) {
            return Err("No adjacent group".into());
        }
        let a = &self.groups[group];
        let b = &self.groups[group + 1];
        if a.date.is_some() && b.date.is_some() && a.date != b.date
            || a.customer.is_some() && b.customer.is_some() && a.customer != b.customer
            || a.staff_override.is_some()
                && b.staff_override.is_some()
                && a.staff_override != b.staff_override
        {
            return Err("Resolve conflicting assignments before merging".into());
        }
        let b = self.groups.remove(group + 1);
        let a = &mut self.groups[group];
        a.date = a.date.or(b.date);
        a.customer = a.customer.take().or(b.customer);
        a.staff_override = a.staff_override.take().or(b.staff_override);
        a.photos.extend(b.photos);
        Ok(())
    }

    pub fn move_photo(&mut self, from: usize, photo: usize, to: usize) -> Result<(), String> {
        if from == to
            || from >= self.groups.len()
            || to >= self.groups.len()
            || photo >= self.groups[from].photos.len()
        {
            return Err("Invalid photo or group".into());
        }
        let photo = self.groups[from].photos.remove(photo);
        self.groups[to].photos.push(photo);
        if self.groups[from].photos.is_empty() {
            self.groups.remove(from);
        }
        Ok(())
    }

    pub fn hold_photo(&mut self, group: usize, photo: usize) -> Result<(), String> {
        if group >= self.groups.len() || photo >= self.groups[group].photos.len() {
            return Err("Invalid photo or group".into());
        }
        let photo = self.groups[group].photos.remove(photo);
        self.held.push(PendingHold {
            photo,
            reason: HoldReason::ManualHold,
        });
        if self.groups[group].photos.is_empty() {
            self.groups.remove(group);
        }
        Ok(())
    }

    pub fn hold_group(&mut self, group: usize) -> Result<(), String> {
        if group >= self.groups.len() {
            return Err("Unknown group".into());
        }
        let group = self.groups.remove(group);
        for photo in group.photos {
            let reason = if group.date.is_none() {
                HoldReason::MissingDate
            } else if photo.warnings.contains(&PhotoWarning::MetadataConflict) {
                HoldReason::MetadataConflict
            } else if group.customer.is_none() {
                HoldReason::UnknownCustomer
            } else {
                HoldReason::ManualHold
            };
            self.held.push(PendingHold { photo, reason });
        }
        Ok(())
    }

    /// Explicitly accept a date, including any conflicting or missing metadata.
    pub fn confirm_date(&mut self, index: usize, date: Date) -> Result<(), String> {
        let group = self.groups.get_mut(index).ok_or("Unknown group")?;
        group.date = Some(date);
        for photo in &group.photos {
            self.reviewed_dates.insert(photo.path.clone(), date);
        }
        Ok(())
    }

    /// Whether group `index` holds photos with warnings whose Delivery Date
    /// has not been confirmed with [`confirm_date`](Self::confirm_date) for
    /// the group's current date. Final review blocks such a group.
    pub fn date_needs_review(&self, index: usize) -> bool {
        self.groups.get(index).is_some_and(|group| {
            group.photos.iter().any(|photo| {
                !photo.warnings.is_empty()
                    && (group.date.is_none()
                        || self.reviewed_dates.get(&photo.path) != group.date.as_ref())
            })
        })
    }

    /// The Photo Holding Folder this session's photo paths are relative to,
    /// for a review of held photos; `None` when they are relative to the
    /// Photo Intake Folder.
    pub fn holding_root(&self) -> Option<&Path> {
        self.holding_root.as_deref()
    }

    pub fn set_session_staff(&mut self, staff: Option<String>) {
        self.session_staff = staff;
    }

    pub fn set_staff_override(
        &mut self,
        index: usize,
        staff: Option<String>,
    ) -> Result<(), String> {
        self.groups
            .get_mut(index)
            .ok_or("Unknown group")?
            .staff_override = staff;
        Ok(())
    }

    /// Refreshes the catalog from the configured Proof Forum; failures are never hidden.
    pub fn refresh_catalog(
        &mut self,
        settings: &Settings,
        forum: &dyn ProofForum,
    ) -> Result<(), String> {
        let posts = forum
            .list_customer_posts()
            .map_err(|error| error.to_string())?;
        let mut customers = known_customers(settings).map_err(|error| error.to_string())?;
        for post in &posts {
            if !customers.contains(&post.title) {
                customers.push(post.title.clone());
            }
        }
        for group in &self.groups {
            if let Some(customer) = &group.customer
                && !customers.contains(customer)
            {
                customers.push(customer.clone());
            }
        }
        customers.sort();
        self.customers = customers;
        self.catalog_posts = posts
            .into_iter()
            .map(|post| CatalogPost {
                id: post.id.0,
                title: post.title,
            })
            .collect();
        Ok(())
    }

    pub fn catalog_posts(&self) -> &[CatalogPost] {
        &self.catalog_posts
    }

    /// Explicitly chooses one Post, including when multiple Posts have the same title.
    pub fn link_post(&mut self, group: usize, post: &CustomerPostId) -> Result<(), String> {
        let candidate = self
            .catalog_posts
            .iter()
            .find(|candidate| candidate.id == post.0)
            .ok_or("Unknown Customer Post")?;
        let target = self.groups.get_mut(group).ok_or("Unknown group")?;
        let name = target
            .customer
            .as_deref()
            .filter(|name| normalize_customer(name) == normalize_customer(&candidate.title))
            .unwrap_or(&candidate.title)
            .to_owned();
        self.selected_posts.insert(name.clone(), post.0.clone());
        self.approved_posts.remove(&name);
        self.created_customer_similarities.remove(&name);
        self.chosen_customers.insert(name.clone());
        target.customer = Some(name);
        Ok(())
    }
    pub fn similar_customers(&self, name: &str) -> Vec<String> {
        let name = normalize_customer(name);
        self.customers
            .iter()
            .filter(|customer| normalize_customer(customer) == name)
            .cloned()
            .collect()
    }

    pub fn select_customer(&mut self, group: usize, name: &str) -> Result<(), String> {
        if !self.customers.iter().any(|customer| customer == name) {
            return Err("Unknown Customer".into());
        }
        self.groups.get_mut(group).ok_or("Unknown group")?.customer = Some(name.into());
        self.chosen_customers.insert(name.into());
        Ok(())
    }

    pub fn create_customer(&mut self, group: usize, name: &str) -> Result<(), String> {
        let name = name.trim();
        // One directory cannot represent two identities with the exact same name;
        // the upload engine also resolves an existing exact title on first upload.
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains(['/', '\\'])
            || self.catalog_posts.iter().any(|post| post.title == name)
            || self.selected_posts.contains_key(name)
        {
            return Err("Invalid or existing Customer name".into());
        }
        let similar = self.similar_customers(name);
        let approved: Vec<_> = self
            .catalog_posts
            .iter()
            .filter(|post| normalize_customer(&post.title) == normalize_customer(name))
            .map(|post| post.id.clone())
            .collect();
        let group = self.groups.get_mut(group).ok_or("Unknown group")?;
        if !self.customers.iter().any(|customer| customer == name) {
            self.customers.push(name.into());
        }
        self.created_customer_similarities
            .insert(name.into(), similar);
        self.approved_posts.insert(name.into(), approved);
        self.started_new_customers.remove(name);
        self.chosen_customers.insert(name.into());
        group.customer = Some(name.into());
        Ok(())
    }

    pub fn final_review(&self, ledger: &UploadLedger) -> Result<FinalReview<'_>, String> {
        let mut blockers = Vec::new();
        let mut deliveries = std::collections::HashMap::new();
        let mut post_customers = std::collections::HashMap::new();
        let mut groups = Vec::new();
        for group in &self.groups {
            let customer = group.customer.as_deref();
            let staff = group
                .staff_override
                .as_deref()
                .or(self.session_staff.as_deref());
            let linked = customer
                .map(|name| ledger.customer_post(name))
                .transpose()
                .map_err(|e| e.to_string())?
                .flatten();
            let selected =
                customer.and_then(|name| self.selected_posts.get(name).map(String::as_str));
            let post_id = selected
                .map(str::to_owned)
                .or_else(|| linked.as_ref().map(|post| post.0.clone()));
            groups.push(FinalGroup {
                customer,
                date: group.date,
                staff,
                photos: &group.photos,
                post_id: post_id.clone(),
            });
            let Some(customer) = customer else {
                blockers.push("Every group needs a Customer".into());
                continue;
            };
            let Some(date) = group.date else {
                blockers.push("Every group needs a Delivery Date".into());
                continue;
            };
            if !valid_customer(customer) || !self.customers.iter().any(|known| known == customer) {
                blockers.push("Invalid Customer".into());
            }
            if !self.chosen_customers.contains(customer) {
                blockers.push("Choose or create the Customer explicitly".into());
            }
            if group.photos.iter().any(|photo| {
                !photo.warnings.is_empty() && self.reviewed_dates.get(&photo.path) != Some(&date)
            }) {
                blockers
                    .push("Review and confirm the Delivery Date for photos with warnings".into());
            }
            if let Some(previous) = deliveries.insert((customer, date), staff)
                && previous != staff
            {
                blockers.push("Groups for one Delivery have conflicting Responsible Staff".into());
            }
            if let Some(id) = post_id.as_deref()
                && let Some(previous) = post_customers.insert(id.to_owned(), customer)
                && previous != customer
            {
                blockers.push("Customer Post is assigned to multiple Customers".into());
            }
            let candidates: Vec<_> = self
                .catalog_posts
                .iter()
                .filter(|post| normalize_customer(&post.title) == normalize_customer(customer))
                .collect();
            if let Some(id) = selected {
                if !candidates.iter().any(|post| post.id == id) {
                    blockers.push("Selected Customer Post no longer exists".into());
                } else if !ledger
                    .post_available_for_customer(customer, &CustomerPostId(id.into()))
                    .map_err(|e| e.to_string())?
                {
                    blockers.push("Customer Post is already linked to another Customer".into());
                }
            } else if let Some(post) = linked {
                if !self
                    .catalog_posts
                    .iter()
                    .any(|candidate| candidate.id == post.0)
                {
                    blockers.push("Linked Customer Post was not found in the Proof Forum".into());
                }
                if self.approved_posts.contains_key(customer)
                    && !self.started_new_customers.contains(customer)
                {
                    blockers.push(
                        "An already linked Customer cannot be created as a new Customer".into(),
                    );
                }
                if !ledger
                    .post_available_for_customer(customer, &post)
                    .map_err(|e| e.to_string())?
                {
                    blockers.push("Customer Post is already linked to another Customer".into());
                }
            } else if !candidates.is_empty() {
                match self.approved_posts.get(customer) {
                    None => blockers
                        .push("Choose an existing Post or explicitly create a new Customer".into()),
                    Some(approved)
                        if candidates
                            .iter()
                            .any(|post| post.title == customer || !approved.contains(&post.id)) =>
                    {
                        blockers.push("Customer Post candidates changed; review them again".into())
                    }
                    _ => (),
                }
            }
        }
        Ok(FinalReview {
            groups,
            duplicates: &self.duplicates,
            held: &self.held,
            failures: &self.failures,
            blockers,
        })
    }

    /// Builds an owned final-review summary so UI rendering never opens SQLite.
    pub fn final_review_summary(&self, ledger: &UploadLedger) -> Result<Vec<String>, String> {
        let review = self.final_review(ledger)?;
        let mut lines = review
            .groups
            .iter()
            .map(|group| {
                format!(
                    "{} / {} / {} / {}",
                    group.customer.unwrap_or("—"),
                    group
                        .date
                        .map_or_else(|| "—".into(), |date| date.to_string()),
                    group.staff.unwrap_or("—"),
                    group.post_id.as_deref().unwrap_or("—")
                )
            })
            .collect::<Vec<_>>();
        lines.extend(review.blockers);
        Ok(lines)
    }

    /// Revalidates the current forum before any confirmation effects.
    pub fn confirm_with_forum(
        &mut self,
        settings: &Settings,
        ledger: &mut UploadLedger,
        forum: &dyn ProofForum,
    ) -> Result<Confirmation, String> {
        self.refresh_catalog(settings, forum)?;
        let review = self.final_review(ledger)?;
        if !review.blockers.is_empty() {
            return Err(review.blockers.join("\n"));
        }
        self.started_new_customers
            .extend(self.groups.iter().filter_map(|group| {
                group
                    .customer
                    .as_ref()
                    .filter(|customer| self.approved_posts.contains_key(*customer))
                    .cloned()
            }));
        self.save_draft(settings, ledger)?;
        self.confirm(settings, ledger)
    }

    /// Confirm all assigned groups. Failures remain in the session for retry.
    fn confirm(
        &mut self,
        settings: &Settings,
        ledger: &mut UploadLedger,
    ) -> Result<Confirmation, String> {
        use std::collections::HashMap;
        let intake = settings
            .photo_intake
            .intake_folder
            .as_ref()
            .ok_or("Photo Intake Folder is not configured")?;
        reject_redirected_ancestors(intake).map_err(|error| error.to_string())?;
        reject_redirected_ancestors(&settings.proof_folder).map_err(|error| error.to_string())?;
        let root = Directory::open(intake).map_err(|error| error.to_string())?;
        let intake = Intake::new(settings, root).map_err(|notice| notice.key.to_string())?;
        intake
            .check_boundaries()
            .map_err(|notice| notice.key.to_string())?;
        let mut deliveries = HashMap::new();
        for group in &self.groups {
            let customer = group
                .customer
                .as_deref()
                .ok_or("Every group needs a Customer")?;
            let date = group.date.ok_or("Every group needs a Delivery Date")?;
            if group.photos.iter().any(|photo| {
                !photo.warnings.is_empty() && self.reviewed_dates.get(&photo.path) != Some(&date)
            }) {
                return Err("Review and confirm the Delivery Date for photos with warnings".into());
            }
            if !valid_customer(customer) || !self.customers.iter().any(|known| known == customer) {
                return Err("Invalid Customer".into());
            }
            let staff = group
                .staff_override
                .as_deref()
                .or(self.session_staff.as_deref());
            let key = (customer, date);
            if let Some(previous) = deliveries.insert(key, staff)
                && previous != staff
            {
                return Err("Groups for one Delivery have conflicting Responsible Staff".into());
            }
        }
        // Persist the source identity and intended destination before any file moves.
        // An already occupied destination is never claimed as our own operation.
        if self.holding_root.is_none() {
            for group in &self.groups {
                let delivery = settings
                    .proof_folder
                    .join(group.customer.as_deref().unwrap())
                    .join(group.date.unwrap().to_string());
                for photo in &group.photos {
                    let Some(name) = photo.path.file_name() else {
                        continue;
                    };
                    let destination = delivery.join(name);
                    if let Some(operation) = self.accepted_moves.get(&photo.path) {
                        if operation.destination == destination || operation.destination.exists() {
                            continue;
                        }
                        let Ok(source) = checked_source(&intake, &photo.path) else {
                            continue;
                        };
                        if !file_hash(&source).is_ok_and(|hash| hash == operation.hash) {
                            continue;
                        }
                    }
                    if !matches!(&fs::symlink_metadata(&destination), Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory))
                    {
                        continue;
                    }
                    if let Ok(source) = checked_source(&intake, &photo.path)
                        && let Ok(hash) = file_hash(&source)
                    {
                        self.accepted_moves
                            .insert(photo.path.clone(), AcceptedMove { destination, hash });
                    }
                }
            }
        }
        self.save_draft(settings, ledger)?;
        let mut result = Confirmation {
            moved: Vec::new(),
            failures: Vec::new(),
            duplicates: Vec::new(),
        };
        self.duplicates.retain(|duplicate| {
            let attempt = (|| -> io::Result<()> {
                let retained = checked_source(&intake, &duplicate.retained)?;
                let destination = quarantine_destination(
                    settings,
                    &intake,
                    settings.photo_intake.duplicates_folder.as_deref(),
                    &duplicate.path,
                )?;
                match checked_source(&intake, &duplicate.path) {
                    Ok(source) => {
                        if file_hash(&source)? != duplicate.hash || !same_bytes(&source, &retained)?
                        {
                            return Err(io::Error::other(
                                "Duplicate or retained photo changed since review",
                            ));
                        }
                        move_without_clobber(&source, &destination)
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        if file_hash(&destination)? == duplicate.hash
                            && same_bytes(&destination, &retained)?
                        {
                            Ok(())
                        } else {
                            Err(io::Error::other(
                                "Duplicate or retained photo changed since review",
                            ))
                        }
                    }
                    Err(error) => Err(error),
                }
            })();
            match attempt {
                Ok(()) => {
                    result.duplicates.push(duplicate.clone());
                    false
                }
                Err(error) => {
                    result.failures.push(MoveFailure {
                        path: duplicate.path.clone(),
                        error: error.to_string(),
                    });
                    true
                }
            }
        });
        if !self.duplicates.is_empty() {
            self.failures = result.failures.clone();
            self.save_draft(settings, ledger)?;
            return Ok(result);
        }
        self.failures.clear();
        self.save_draft(settings, ledger)?;
        self.held.retain(|held| {
            if let Some(root) = &self.holding_root {
                let attempt = (|| -> io::Result<()> {
                    let configured =
                        settings
                            .photo_intake
                            .holding_folder
                            .as_deref()
                            .ok_or_else(|| {
                                io::Error::other("Photo Holding Folder is not configured")
                            })?;
                    reject_redirected_ancestors(configured)?;
                    if Directory::open(configured)?.path != *root {
                        return Err(io::Error::other("Photo Holding Folder changed"));
                    }
                    let hash = self
                        .held_hashes
                        .get(&held.photo.path)
                        .ok_or_else(|| io::Error::other("Unknown held photo"))?;
                    let source = checked_held_source(root, &held.photo.path)?;
                    if file_hash(&source)? != *hash {
                        return Err(io::Error::other("Held photo changed"));
                    }
                    let reason = serde_json::to_string(&held.reason).map_err(io::Error::other)?;
                    ledger.update_held_reason(
                        source
                            .to_str()
                            .ok_or_else(|| io::Error::other("Invalid holding path"))?,
                        hash,
                        &reason,
                    )
                })();
                return match attempt {
                    Ok(()) => false,
                    Err(error) => {
                        result.failures.push(MoveFailure {
                            path: held.photo.path.clone(),
                            error: error.to_string(),
                        });
                        true
                    }
                };
            }
            let attempt = (|| -> io::Result<()> {
                let destination = quarantine_destination(
                    settings,
                    &intake,
                    settings.photo_intake.holding_folder.as_deref(),
                    &held.photo.path,
                )?;
                let source = intake.root.path.join(&held.photo.path);
                let source_text = source
                    .to_str()
                    .ok_or_else(|| io::Error::other("Invalid source path"))?;
                let destination_text = destination
                    .to_str()
                    .ok_or_else(|| io::Error::other("Invalid holding path"))?;
                let reason = serde_json::to_string(&held.reason).map_err(io::Error::other)?;
                match checked_source(&intake, &held.photo.path) {
                    Ok(source) => {
                        let hash = file_hash(&source)?;
                        ledger.record_held_photo(
                            source_text,
                            destination_text,
                            &reason,
                            &hash,
                            false,
                        )?;
                        move_without_clobber(&source, &destination)?;
                        ledger.record_held_photo(
                            source_text,
                            destination_text,
                            &reason,
                            &hash,
                            true,
                        )
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        let hash = ledger
                            .held_photo_hash(source_text, destination_text, &reason)?
                            .ok_or(error)?;
                        if file_hash(&destination)? != hash {
                            return Err(io::Error::other("Held photo changed"));
                        }
                        ledger.record_held_photo(
                            source_text,
                            destination_text,
                            &reason,
                            &hash,
                            true,
                        )
                    }
                    Err(error) => Err(error),
                }
            })();
            match attempt {
                Ok(()) => false,
                Err(error) => {
                    result.failures.push(MoveFailure {
                        path: held.photo.path.clone(),
                        error: error.to_string(),
                    });
                    true
                }
            }
        });
        let holding_root = self.holding_root.as_ref();
        for group in &mut self.groups {
            let customer = group.customer.as_deref().expect("validated Customer");
            let date = group.date.expect("validated date");
            let customer_dir = settings.proof_folder.join(customer);
            let delivery = customer_dir.join(date.to_string());
            let staff = group
                .staff_override
                .as_deref()
                .or(self.session_staff.as_deref());
            let prepare = (|| -> io::Result<()> {
                if !settings.proof_folder.exists() {
                    fs::create_dir_all(&settings.proof_folder)?;
                }
                let root_type = fs::symlink_metadata(&settings.proof_folder)?.file_type();
                if root_type.is_symlink() || !root_type.is_dir() {
                    return Err(io::Error::other("Redirected Proof Folder"));
                }
                Intake::new(settings, Directory::open(&intake.root.path)?)
                    .and_then(|current| current.check_boundaries())
                    .map_err(|notice| io::Error::other(notice.key))?;
                #[cfg(windows)]
                check_customer_case(&settings.proof_folder, customer)?;
                ensure_directory(&customer_dir)?;
                ensure_directory(&delivery)?;
                if let Some(id) = self.selected_posts.get(customer) {
                    let post = CustomerPostId(id.clone());
                    if ledger.customer_post(customer)?.as_ref() != Some(&post) {
                        ledger.resolve_identity(
                            UploadNamespace::Customer,
                            &settings.proof_folder,
                            customer,
                            &post,
                            None,
                        )?;
                    }
                }
                if let Some(post) = ledger.customer_post(customer)? {
                    ledger.remember_link(
                        UploadNamespace::Customer,
                        &settings.proof_folder,
                        customer,
                        &post,
                    )?;
                }
                if self.approved_posts.contains_key(customer) {
                    for post in self.catalog_posts.iter().filter(|post| {
                        normalize_customer(&post.title) == normalize_customer(customer)
                    }) {
                        ledger.approve_new_customer(customer, &post.title)?;
                    }
                }
                if let Some(similar) = self.created_customer_similarities.get(customer) {
                    for existing in similar {
                        ledger.approve_new_customer(customer, existing)?;
                    }
                }
                ledger.set_delivery_staff(customer, date, staff)
            })();
            group.photos.retain(|photo| {
                let attempt = match &prepare {
                    Ok(()) => (|| {
                        let name = photo
                            .path
                            .file_name()
                            .ok_or_else(|| io::Error::other("Invalid photo name"))?;
                        let destination = delivery.join(name);
                        if let Some(root) = holding_root {
                            let configured =
                                settings.photo_intake.holding_folder.as_deref().ok_or_else(
                                    || io::Error::other("Photo Holding Folder is not configured"),
                                )?;
                            reject_redirected_ancestors(configured)?;
                            if Directory::open(configured)?.path != *root {
                                return Err(io::Error::other("Photo Holding Folder changed"));
                            }
                            let hash = self
                                .held_hashes
                                .get(&photo.path)
                                .ok_or_else(|| io::Error::other("Unknown held photo"))?;
                            match checked_held_source(root, &photo.path) {
                                Ok(source) => {
                                    if file_hash(&source)? != *hash {
                                        return Err(io::Error::other("Held photo changed"));
                                    }
                                    move_without_clobber(&source, &destination)?;
                                }
                                Err(error)
                                    if error.kind() == io::ErrorKind::NotFound
                                        && file_hash(&destination)
                                            .is_ok_and(|actual| actual == *hash) => {}
                                Err(error) => return Err(error),
                            }
                            ledger.remove_held_photo(
                                root.join(&photo.path)
                                    .to_str()
                                    .ok_or_else(|| io::Error::other("Invalid holding path"))?,
                            )?;
                            Ok(())
                        } else {
                            let operation =
                                self.accepted_moves.get(&photo.path).ok_or_else(|| {
                                    io::Error::new(
                                        io::ErrorKind::AlreadyExists,
                                        "Destination already exists or source unavailable",
                                    )
                                })?;
                            if operation.destination != destination {
                                return Err(io::Error::other(
                                    "Photo destination changed since move began",
                                ));
                            }
                            match checked_source(&intake, &photo.path) {
                                Ok(source) => {
                                    if file_hash(&source)? != operation.hash {
                                        return Err(io::Error::other(
                                            "Photo changed since move began",
                                        ));
                                    }
                                    match move_without_clobber(&source, &destination) {
                                        Err(error)
                                            if error.kind() == io::ErrorKind::AlreadyExists
                                                && destination_matches(
                                                    &destination,
                                                    &operation.hash,
                                                )?
                                                && same_bytes(&source, &destination)? =>
                                        {
                                            fs::remove_file(source)
                                        }
                                        result => result,
                                    }
                                }
                                Err(error)
                                    if error.kind() == io::ErrorKind::NotFound
                                        && destination_matches(&destination, &operation.hash)
                                            .unwrap_or(false) =>
                                {
                                    Ok(())
                                }
                                Err(error) => Err(error),
                            }
                        }
                    })(),
                    Err(error) => Err(io::Error::other(error.to_string())),
                };
                match attempt {
                    Ok(()) => {
                        result.moved.push(photo.path.clone());
                        false
                    }
                    Err(error) => {
                        result.failures.push(MoveFailure {
                            path: photo.path.clone(),
                            error: error.to_string(),
                        });
                        true
                    }
                }
            });
        }
        self.groups.retain(|group| !group.photos.is_empty());
        self.failures = result.failures.clone();
        if self.groups.is_empty() && self.duplicates.is_empty() && self.held.is_empty() {
            Self::cancel_draft(settings, ledger)?;
        } else {
            self.save_draft(settings, ledger)?;
        }
        Ok(result)
    }
}

fn filename_date(path: &Path) -> (Option<Date>, Option<DateTime>) {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return (None, None);
    };
    let bytes = name.as_bytes();
    let mut date_only = None;
    for i in 0..bytes.len().saturating_sub(7) {
        if i > 0 && bytes[i - 1].is_ascii_digit() {
            continue;
        }
        let part = &bytes[i..i + 8];
        if !part.iter().all(u8::is_ascii_digit) || bytes.get(i + 8).is_some_and(u8::is_ascii_digit)
        {
            continue;
        }
        let s = std::str::from_utf8(part).unwrap();
        let Ok(date) = format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]).parse::<Date>() else {
            continue;
        };
        let timestamp = bytes.get(i + 8..i + 15).and_then(|time| {
            if time[0] != b'_'
                || !time[1..].iter().all(u8::is_ascii_digit)
                || bytes.get(i + 15).is_some_and(u8::is_ascii_digit)
            {
                return None;
            }
            let t = std::str::from_utf8(&time[1..]).ok()?;
            format!("{date}T{}:{}:{}", &t[0..2], &t[2..4], &t[4..6])
                .parse()
                .ok()
        });
        if timestamp.is_some() {
            return (Some(date), timestamp);
        }
        date_only.get_or_insert(date);
    }
    (date_only, None)
}

fn read_exif(path: &Path) -> Option<exif::Exif> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(crate::heic::is_heic_extension)
    {
        let bytes = fs::read(path).ok()?;
        let context = libheif_rs::HeifContext::read_from_bytes(&bytes).ok()?;
        let handle = context.primary_image_handle().ok()?;
        let mut ids = [0; 16];
        let count = handle.metadata_block_ids(&mut ids, b"Exif");
        return ids[..count].iter().find_map(|&id| {
            let data = handle.metadata(id).ok()?;
            let offset = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as usize;
            exif::Reader::new()
                .read_raw(data.get(4 + offset..)?.to_vec())
                .ok()
        });
    }
    let file = fs::File::open(path).ok()?;
    exif::Reader::new()
        .read_from_container(&mut io::BufReader::new(file))
        .ok()
}

fn metadata(path: &Path) -> (Option<DateTime>, Option<String>) {
    let Some(exif) = read_exif(path) else {
        return (None, None);
    };
    let timestamp = [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ]
    .into_iter()
    .find_map(|tag| {
        let field = exif.get_field(tag, exif::In::PRIMARY)?;
        let exif::Value::Ascii(values) = &field.value else {
            return None;
        };
        let value = std::str::from_utf8(values.first()?).ok()?;
        let b = value.as_bytes();
        if b.len() < 19
            || b[4] != b':'
            || b[7] != b':'
            || b[10] != b' '
            || b[13] != b':'
            || b[16] != b':'
            || ![0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
                .into_iter()
                .all(|r| b[r].iter().all(u8::is_ascii_digit))
        {
            return None;
        }
        format!(
            "{}-{}-{}T{}:{}:{}",
            &value[0..4],
            &value[5..7],
            &value[8..10],
            &value[11..13],
            &value[14..16],
            &value[17..19]
        )
        .parse()
        .ok()
    });
    let gps = exif
        .get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
        .zip(exif.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY))
        .map(|(lat, lon)| {
            format!(
                "{}, {}",
                lat.display_value().with_unit(&exif),
                lon.display_value().with_unit(&exif)
            )
        });
    (timestamp, gps)
}

fn groups(root: &Path, photos: &[PathBuf], gap_minutes: u64) -> Vec<PhotoReviewGroup> {
    let mut reviewed: Vec<_> = photos
        .iter()
        .map(|path| {
            let (date, filename_time) = filename_date(path);
            let (exif_time, gps) = metadata(&root.join(path));
            let conflict = match (date, filename_time, exif_time) {
                (Some(_), Some(a), Some(b)) => a != b,
                (Some(a), None, Some(b)) => a != b.date(),
                _ => false,
            };
            let timestamp = filename_time
                .or_else(|| exif_time.map(|t| date.map_or(t, |d| d.to_datetime(t.time()))));
            let date = date.or_else(|| timestamp.map(|t| t.date()));
            let mut warnings = Vec::new();
            if conflict {
                warnings.push(PhotoWarning::MetadataConflict);
            }
            if date.is_none() {
                warnings.push(PhotoWarning::MissingDate);
            } else if timestamp.is_none() {
                warnings.push(PhotoWarning::MissingTime);
            }
            (
                date,
                ReviewPhoto {
                    path: path.clone(),
                    timestamp,
                    exif_timestamp: exif_time,
                    warnings,
                    gps,
                },
            )
        })
        .collect();
    reviewed.sort_by(|(a_date, a), (b_date, b)| {
        (a_date.is_none(), a_date, a.timestamp, &a.path).cmp(&(
            b_date.is_none(),
            b_date,
            b.timestamp,
            &b.path,
        ))
    });
    let mut groups: Vec<PhotoReviewGroup> = Vec::new();
    let mut previous: Option<DateTime> = None;
    for (date, photo) in reviewed {
        let split = match groups.last() {
            None => true,
            Some(group) if group.date != date => true,
            Some(_) => match (previous, photo.timestamp) {
                (Some(a), Some(b)) => {
                    b.duration_since(a).as_secs() as u64 > gap_minutes.saturating_mul(60)
                }
                (None, None) => false,
                _ => true,
            },
        };
        if split {
            groups.push(PhotoReviewGroup {
                date,
                photos: Vec::new(),
            });
        }
        previous = photo.timestamp;
        groups.last_mut().unwrap().photos.push(photo);
    }
    groups
}

// Resolve every existing component, retaining missing suffixes so validation
// also protects folders that will be created later.
fn prospective_path(path: &Path) -> Result<PathBuf, Notice> {
    use std::path::Component;
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| scan_error(path, error))?
            .join(path)
    };
    let mut result = PathBuf::new();
    for component in absolute.components() {
        match component {
            // A Windows drive prefix is not a directory until the root follows.
            Component::Prefix(prefix) => result.push(prefix.as_os_str()),
            Component::CurDir => continue,
            Component::ParentDir => {
                result.pop();
            }
            _ => {
                result.push(component.as_os_str());
                match fs::canonicalize(&result) {
                    Ok(resolved) => result = resolved,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        if fs::symlink_metadata(&result)
                            .is_ok_and(|metadata| metadata.file_type().is_symlink())
                        {
                            return Err(scan_error(&result, error));
                        }
                    }
                    Err(error) => return Err(scan_error(&result, error)),
                }
            }
        }
    }
    Ok(result)
}

fn path_contains(parent: &Path, child: &Path) -> Result<bool, Notice> {
    if child.starts_with(parent) {
        return Ok(true);
    }
    // Windows drive mappings and UNC paths may refer to the same ancestors.
    #[cfg(windows)]
    for a in parent
        .ancestors()
        .filter(|path| path.is_absolute() && path.is_dir())
    {
        let a_id = Handle::from_path(a).map_err(|error| scan_error(a, error))?;
        for b in child
            .ancestors()
            .filter(|path| path.is_absolute() && path.is_dir())
        {
            let b_id = Handle::from_path(b).map_err(|error| scan_error(b, error))?;
            if a_id == b_id
                && child
                    .strip_prefix(b)
                    .unwrap()
                    .starts_with(parent.strip_prefix(a).unwrap())
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Checks the proposed organizer and Proof Folder settings before saving them.
pub fn validate_folders(settings: &Settings) -> Result<(), Notice> {
    let folders = &settings.photo_intake;
    let intake = folders
        .intake_folder
        .as_deref()
        .map(prospective_path)
        .transpose()?;
    let duplicates = folders
        .duplicates_folder
        .as_deref()
        .map(prospective_path)
        .transpose()?;
    let holding = folders
        .holding_folder
        .as_deref()
        .map(prospective_path)
        .transpose()?;
    let review = intake
        .as_ref()
        .map(|root| prospective_path(&root.join("Review")))
        .transpose()?;
    let proof = prospective_path(&settings.proof_folder)?;
    let paths = [
        intake.as_deref(),
        duplicates.as_deref(),
        holding.as_deref(),
        review.as_deref(),
        Some(proof.as_path()),
    ];
    for (i, first) in paths.iter().enumerate() {
        for (j, second) in paths.iter().enumerate().skip(i + 1) {
            let (Some(first), Some(second)) = (first, second) else {
                continue;
            };
            if i == 0 && j == 3 {
                continue;
            } // Review is reserved inside intake.
            let forward = path_contains(first, second)?;
            let reverse = path_contains(second, first)?;
            if i == 0 && j == 1 && forward && !reverse {
                continue;
            } // Nested Duplicates is allowed.
            if forward || reverse {
                let key = if i == 0 && j == 2 && forward && !reverse {
                    "intake-holding-overlap"
                } else {
                    "intake-folder-overlap"
                };
                return Err(Notice::new(key).arg("path", second.display()));
            }
        }
    }
    Ok(())
}

/// Reads only the active intake. An unconfigured intake has no review;
/// an unreadable intake produces an error rather than a partial review.
pub fn scan_intake(settings: &Settings) -> Result<Option<IntakeReview>, Notice> {
    let Some(path) = &settings.photo_intake.intake_folder else {
        return Ok(None);
    };
    let root = Directory::open(path).map_err(|error| scan_error(path, error))?;
    let intake = Intake::new(settings, root)?;
    intake.check_boundaries()?;

    let mut photos = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative_dir) = pending.pop() {
        let dir = intake.root.path.join(&relative_dir);
        if !relative_dir.as_os_str().is_empty() && intake.exclude(&dir)? {
            continue;
        }
        for entry in fs::read_dir(&dir).map_err(|error| scan_error(&dir, error))? {
            let entry = entry.map_err(|error| scan_error(&dir, error))?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let file_type = entry.file_type().map_err(|error| scan_error(&dir, error))?;
            // Windows FileType treats name-surrogate reparse points (including
            // junctions) as links, but leaves cloud placeholders as files/directories.
            if file_type.is_symlink() {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
                let metadata = entry.metadata().map_err(|error| scan_error(&dir, error))?;
                if metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0 {
                    continue;
                }
            }
            if file_type.is_dir() {
                pending.push(relative_dir.join(name));
            } else if file_type.is_file() && is_photo(&name) {
                photos.push(relative_dir.join(name));
            }
        }
    }
    photos.sort_unstable();
    let mut hashes = std::collections::HashMap::<String, Vec<PathBuf>>::new();
    let mut duplicates = Vec::new();
    for photo in &photos {
        let source =
            checked_source(&intake, photo).map_err(|error| scan_error(&path.join(photo), error))?;
        let hash = file_hash(&source).map_err(|error| scan_error(&source, error))?;
        let mut match_path = None;
        for retained in hashes.get(&hash).into_iter().flatten() {
            let retained_source = checked_source(&intake, retained)
                .map_err(|error| scan_error(&path.join(retained), error))?;
            if same_bytes(&source, &retained_source).map_err(|error| scan_error(&source, error))? {
                match_path = Some(retained.clone());
                break;
            }
        }
        if let Some(retained) = match_path {
            duplicates.push(DuplicatePhoto {
                path: photo.clone(),
                retained,
                hash,
            });
        } else {
            hashes.entry(hash).or_default().push(photo.clone());
        }
    }
    let groups = groups(path, &photos, settings.photo_intake.rolling_gap_minutes);
    Ok(Some(IntakeReview {
        photos,
        groups,
        duplicates,
    }))
}

struct Intake {
    root: Directory,
    proof: Option<Directory>,
    duplicates: Option<Directory>,
    holding: Option<Directory>,
    review: Option<Directory>,
}

impl Intake {
    fn new(settings: &Settings, root: Directory) -> Result<Self, Notice> {
        let folders = &settings.photo_intake;
        let review_path = root.path.join("Review");
        Ok(Self {
            root,
            proof: Directory::existing(Some(&settings.proof_folder))?,
            duplicates: Directory::existing(folders.duplicates_folder.as_deref())?,
            holding: Directory::existing(folders.holding_folder.as_deref())?,
            review: Directory::existing(Some(&review_path))?,
        })
    }

    fn outputs(&self) -> impl Iterator<Item = &Directory> {
        [&self.duplicates, &self.holding, &self.review]
            .into_iter()
            .flatten()
    }

    fn check_boundaries(&self) -> Result<(), Notice> {
        if let Some(proof) = &self.proof
            && (self.root.contains(proof)? || proof.contains(&self.root)?)
        {
            return Err(self.overlap());
        }
        for output in self.outputs() {
            if output.contains(&self.root)? {
                return Err(self.overlap());
            }
        }
        Ok(())
    }

    fn exclude(&self, path: &Path) -> Result<bool, Notice> {
        let id = Handle::from_path(path).map_err(|error| scan_error(path, error))?;
        if self.proof.as_ref().is_some_and(|proof| proof.id == id) {
            return Err(self.overlap());
        }
        Ok(self.outputs().any(|output| output.id == id))
    }

    fn overlap(&self) -> Notice {
        Notice::new("intake-folder-overlap").arg("path", self.root.path.display())
    }
}

struct Directory {
    path: PathBuf,
    id: Handle,
}

impl Directory {
    fn open(path: &Path) -> io::Result<Self> {
        let path = fs::canonicalize(path)?;
        if !fs::metadata(&path)?.is_dir() {
            return Err(io::Error::from(io::ErrorKind::NotADirectory));
        }
        let id = Handle::from_path(&path)?;
        Ok(Self { path, id })
    }

    fn existing(path: Option<&Path>) -> Result<Option<Self>, Notice> {
        let Some(path) = path else {
            return Ok(None);
        };
        match Self::open(path) {
            Ok(directory) => Ok(Some(directory)),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(scan_error(path, error)),
        }
    }

    fn contains(&self, other: &Self) -> Result<bool, Notice> {
        if other.path.starts_with(&self.path) || self.id == other.id {
            return Ok(true);
        }
        // A mapped Windows drive and a UNC path can name the same directory
        // without sharing a lexical prefix. Compare the ancestor identities.
        #[cfg(windows)]
        for ancestor in other
            .path
            .ancestors()
            .skip(1)
            .filter(|path| path.is_absolute())
        {
            let id = Handle::from_path(ancestor).map_err(|error| scan_error(ancestor, error))?;
            if self.id == id {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn scan_error(path: &Path, error: io::Error) -> Notice {
    Notice::new("intake-scan-error")
        .arg("path", path.display())
        .arg("detail", error)
}
