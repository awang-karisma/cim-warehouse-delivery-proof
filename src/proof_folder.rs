//! Proof Folder scanner: valid Delivery Folders and Unplaced Photos.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

/// Discord's limit on a forum post title, so on a Customer name.
pub const MAX_CUSTOMER_NAME_CHARS: usize = 100;

/// `<Proof Folder>/<Customer>/<YYYY-MM-DD>/` and the Proof Photos in it,
/// sorted by path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryFolder {
    pub customer: String,
    pub delivery_date: Date,
    pub path: PathBuf,
    pub photos: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnplacedReason {
    Root,
    CustomerFolder,
    InvalidDateFormat,
    ImpossibleDate,
    FutureDate,
    TooDeep,
    CustomerNameTooLong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnplacedPhoto {
    pub path: PathBuf,
    pub reason: UnplacedReason,
}

pub struct FolderScan {
    pub deliveries: Vec<DeliveryFolder>,
    pub customers: Vec<String>,
    pub unplaced_photos: Vec<UnplacedPhoto>,
}

/// Visible Customer directories without walking Deliveries or reading photos.
pub(crate) fn customer_names(proof_folder: &Path) -> io::Result<Vec<String>> {
    Ok(visible_entries(proof_folder)?
        .into_iter()
        .filter_map(|(name, path)| path.is_dir().then_some(name))
        .collect())
}

/// Scans valid Delivery Folders and reports all other visible photos.
pub fn scan(proof_folder: &Path, today: Date) -> io::Result<FolderScan> {
    let mut result = FolderScan {
        deliveries: Vec::new(),
        unplaced_photos: Vec::new(),
        customers: Vec::new(),
    };
    for (customer, customer_path) in visible_entries(proof_folder)? {
        if customer_path.is_file() {
            if is_photo(&customer) {
                result.unplaced_photos.push(UnplacedPhoto {
                    path: customer_path,
                    reason: UnplacedReason::Root,
                });
            }
            continue;
        }
        if !customer_path.is_dir() {
            continue;
        }
        result.customers.push(customer.clone());
        if customer.chars().count() > MAX_CUSTOMER_NAME_CHARS {
            collect_unplaced(
                &customer_path,
                UnplacedReason::CustomerNameTooLong,
                &mut result.unplaced_photos,
            )?;
            continue;
        }
        if customer.trim().is_empty() {
            collect_unplaced(
                &customer_path,
                UnplacedReason::CustomerFolder,
                &mut result.unplaced_photos,
            )?;
            continue;
        }
        for (name, path) in visible_entries(&customer_path)? {
            if path.is_file() {
                if is_photo(&name) {
                    result.unplaced_photos.push(UnplacedPhoto {
                        path,
                        reason: UnplacedReason::CustomerFolder,
                    });
                }
                continue;
            }
            if !path.is_dir() {
                continue;
            }
            let reason = if !date_shape_ok(&name) {
                Some(UnplacedReason::InvalidDateFormat)
            } else if delivery_date(&name).is_none() {
                Some(UnplacedReason::ImpossibleDate)
            } else if delivery_date(&name).is_some_and(|date| date > today) {
                Some(UnplacedReason::FutureDate)
            } else {
                None
            };
            if let Some(reason) = reason {
                collect_unplaced(&path, reason, &mut result.unplaced_photos)?;
                continue;
            }
            let delivery_date = delivery_date(&name).unwrap();
            let mut photos = Vec::new();
            for (photo_name, photo_path) in visible_entries(&path)? {
                if photo_path.is_dir() {
                    collect_unplaced(
                        &photo_path,
                        UnplacedReason::TooDeep,
                        &mut result.unplaced_photos,
                    )?;
                } else if photo_path.is_file() && is_photo(&photo_name) {
                    photos.push(photo_path);
                }
            }
            result.deliveries.push(DeliveryFolder {
                customer: customer.clone(),
                delivery_date,
                path,
                photos,
            });
        }
    }
    result
        .deliveries
        .sort_by(|a, b| (&a.customer, a.delivery_date).cmp(&(&b.customer, b.delivery_date)));
    result.unplaced_photos.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

fn collect_unplaced(
    dir: &Path,
    reason: UnplacedReason,
    photos: &mut Vec<UnplacedPhoto>,
) -> io::Result<()> {
    for (name, path) in visible_entries(dir)? {
        if path.is_dir() {
            collect_unplaced(&path, reason.clone(), photos)?;
        } else if path.is_file() && is_photo(&name) {
            photos.push(UnplacedPhoto {
                path,
                reason: reason.clone(),
            });
        }
    }
    Ok(())
}

/// Entries of `dir` whose names are valid UTF-8 and not hidden, sorted.
fn visible_entries(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Ok(name) = entry.file_name().into_string()
            && !name.starts_with('.')
        {
            entries.push((name, entry.path()));
        }
    }
    entries.sort();
    Ok(entries)
}

/// `YYYY-MM-DD`, exactly, and a real calendar date.
fn date_shape_ok(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn delivery_date(name: &str) -> Option<Date> {
    if !date_shape_ok(name) {
        return None;
    }
    Date::new(
        name[0..4].parse().ok()?,
        name[5..7].parse().ok()?,
        name[8..10].parse().ok()?,
    )
    .ok()
}

/// JPEG, PNG and HEIC/HEIF, by extension, case-insensitively.
pub(crate) fn is_photo(file_name: impl AsRef<OsStr>) -> bool {
    Path::new(file_name.as_ref())
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            crate::heic::is_heic_extension(extension)
                || ["jpg", "jpeg", "png"]
                    .iter()
                    .any(|e| extension.eq_ignore_ascii_case(e))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn delivery_folder_names_are_exact_real_dates() {
        assert_eq!(delivery_date("2026-12-17"), Some(date(2026, 12, 17)));
        assert_eq!(delivery_date("2024-02-29"), Some(date(2024, 2, 29)));
        for bad in [
            "2026-02-29",
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-12-00",
            "2026-12-7",
            "17-12-2026",
            "2026_12_17",
            "2026-12-17 ",
            "20261217",
            "+026-12-17",
        ] {
            assert_eq!(delivery_date(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn photos_are_jpeg_png_and_heic_by_extension() {
        for name in [
            "a.jpg", "a.JPG", "a.jpeg", "a.Jpeg", "a.png", "a.PNG", "a.heic", "a.HEIC", "a.heif",
            "a.HeiF",
        ] {
            assert!(is_photo(name), "{name}");
        }
        for name in [
            "a.mp4",
            "Thumbs.db",
            "jpg",
            "heic",
            "a.jpg.txt",
            "a.heic.txt",
        ] {
            assert!(!is_photo(name), "{name}");
        }
    }
}
