//! Application service for reviewing Proof Photos before organization.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use same_file::Handle;

use crate::{notice::Notice, proof_folder::is_photo, settings::Settings};

pub struct IntakeReview {
    /// Paths relative to the configured Photo Intake Folder, sorted by path.
    pub photos: Vec<PathBuf>,
}

/// Checks the proposed organizer and Proof Folder settings before saving them.
pub fn validate_folders(settings: &Settings) -> Result<(), Notice> {
    let Some(root) = Directory::existing(settings.photo_intake.intake_folder.as_deref())? else {
        return Ok(());
    };
    let intake = Intake::new(settings, root)?;
    intake.check_boundaries()?;
    if let Some(holding) = &intake.holding
        && intake.root.contains(holding)?
    {
        return Err(Notice::new("intake-holding-overlap").arg("path", holding.path.display()));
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
    Ok(Some(IntakeReview { photos }))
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
        for ancestor in other.path.ancestors().skip(1) {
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
