//! Application service for reviewing Proof Photos before organization.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::{Date, DateTime};
use same_file::Handle;

use crate::{notice::Notice, proof_folder::is_photo, settings::Settings};

pub struct IntakeReview {
    /// Paths relative to the configured Photo Intake Folder, sorted by path.
    pub photos: Vec<PathBuf>,
    pub groups: Vec<PhotoReviewGroup>,
}

#[derive(Debug)]
pub struct PhotoReviewGroup {
    pub date: Option<Date>,
    pub photos: Vec<ReviewPhoto>,
}

#[derive(Debug)]
pub struct ReviewPhoto {
    pub path: PathBuf,
    pub timestamp: Option<DateTime>,
    pub exif_timestamp: Option<DateTime>,
    pub warnings: Vec<PhotoWarning>,
    pub gps: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PhotoWarning {
    MissingDate,
    MissingTime,
    MetadataConflict,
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
    let groups = groups(path, &photos, settings.photo_intake.rolling_gap_minutes);
    Ok(Some(IntakeReview { photos, groups }))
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
