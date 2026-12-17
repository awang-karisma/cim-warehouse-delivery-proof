//! Proof Folder scanner: from a directory tree to its valid Delivery Folders
//! and their Proof Photos. Anything else is not uploaded; reporting it as
//! Unplaced, with a reason, is ticket 04.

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

/// Every valid Delivery Folder under `proof_folder`, sorted by Customer then
/// Delivery Date. A Delivery Folder is exactly two levels deep, named with a
/// real calendar date that is not after `today`.
pub fn scan(proof_folder: &Path, today: Date) -> io::Result<Vec<DeliveryFolder>> {
    let mut deliveries = Vec::new();
    for (customer, customer_path) in visible_entries(proof_folder)? {
        if !customer_path.is_dir()
            || customer.trim().is_empty()
            || customer.chars().count() > MAX_CUSTOMER_NAME_CHARS
        {
            continue;
        }
        for (name, path) in visible_entries(&customer_path)? {
            let Some(delivery_date) = delivery_date(&name).filter(|d| *d <= today) else {
                continue;
            };
            if !path.is_dir() {
                continue;
            }
            let photos = visible_entries(&path)?
                .into_iter()
                .filter(|(name, path)| is_photo(name) && path.is_file())
                .map(|(_, path)| path)
                .collect();
            deliveries.push(DeliveryFolder {
                customer: customer.clone(),
                delivery_date,
                path,
                photos,
            });
        }
    }
    deliveries.sort_by(|a, b| (&a.customer, a.delivery_date).cmp(&(&b.customer, b.delivery_date)));
    Ok(deliveries)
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
fn delivery_date(name: &str) -> Option<Date> {
    let b = name.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !shape_ok {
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
fn is_photo(file_name: &str) -> bool {
    let Some((_, extension)) = file_name.rsplit_once('.') else {
        return false;
    };
    crate::heic::is_heic_file_name(file_name)
        || ["jpg", "jpeg", "png"]
            .iter()
            .any(|e| extension.eq_ignore_ascii_case(e))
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
