//! Application service for reviewing Proof Photos before organization.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{notice::Notice, proof_folder::is_photo, settings::Settings};

pub struct IntakeReview {
    /// Paths relative to the configured Photo Intake Folder, sorted by path.
    pub photos: Vec<PathBuf>,
}

/// Reads only the active intake. An unconfigured intake has no review;
/// an unreadable intake produces an error rather than a partial review.
pub fn scan_intake(settings: &Settings) -> Result<Option<IntakeReview>, Notice> {
    let folders = &settings.photo_intake;
    let Some(intake) = &folders.intake_folder else {
        return Ok(None);
    };
    let root = fs::canonicalize(intake).map_err(|error| scan_error(intake, error))?;
    let proof = existing_path(&settings.proof_folder)?;
    let review_output = root.join("Review");
    let excluded = [
        folders.duplicates_folder.as_deref(),
        folders.holding_folder.as_deref(),
        Some(review_output.as_path()),
    ]
    .into_iter()
    .flatten()
    .filter_map(|path| existing_path(path).transpose())
    .collect::<Result<Vec<_>, _>>()?;
    if proof.is_some_and(|proof| proof.starts_with(&root) || root.starts_with(proof))
        || excluded.iter().any(|output| root.starts_with(output))
    {
        return Err(Notice::new("intake-folder-overlap").arg("path", intake.display()));
    }

    let mut photos = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative_dir) = pending.pop() {
        let dir = root.join(&relative_dir);
        for entry in fs::read_dir(&dir).map_err(|error| scan_error(&dir, error))? {
            let entry = entry.map_err(|error| scan_error(&dir, error))?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let file_type = entry.file_type().map_err(|error| scan_error(&dir, error))?;
            if file_type.is_symlink() {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                const HIDDEN_OR_REPARSE_POINT: u32 = 0x2 | 0x400;
                let metadata = entry.metadata().map_err(|error| scan_error(&dir, error))?;
                if metadata.file_attributes() & HIDDEN_OR_REPARSE_POINT != 0 {
                    continue;
                }
            }
            if file_type.is_dir() && !excluded.contains(&entry.path()) {
                pending.push(relative_dir.join(name));
            } else if file_type.is_file() && is_photo(&name) {
                photos.push(relative_dir.join(name));
            }
        }
    }
    photos.sort_unstable();
    Ok(Some(IntakeReview { photos }))
}

fn existing_path(path: &Path) -> Result<Option<PathBuf>, Notice> {
    match fs::canonicalize(path) {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(scan_error(path, error)),
    }
}

fn scan_error(path: &Path, error: io::Error) -> Notice {
    Notice::new("intake-scan-error")
        .arg("path", path.display())
        .arg("detail", error)
}
