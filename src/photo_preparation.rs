//! Photo preparation: turns a Pending Photo into the attachment that is
//! uploaded. JPEG and PNG go up unchanged; HEIC/HEIF, which Discord doesn't
//! preview, is converted the right way up to a quality-85 JPEG in the OS temp
//! folder, never next to or over the original. Decoding is CPU-bound: the
//! engine runs it on the caller's thread, which is never the UI thread.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::heic::{self, HeicError};
use crate::proof_forum::PhotoAttachment;

/// Why a photo couldn't be prepared.
#[derive(Debug)]
pub enum PrepareError {
    /// The original couldn't be read.
    Unreadable(io::Error),
    /// A HEIC/HEIF couldn't be decoded or converted.
    Unconvertible(HeicError),
}

/// The attachment to upload for `photo`, named like the original (with a
/// `.jpg` extension when converted).
pub fn prepare(photo: &Path) -> Result<PhotoAttachment, PrepareError> {
    let file_name = photo
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !heic::is_heic_file_name(&file_name) {
        let bytes = fs::read(photo).map_err(PrepareError::Unreadable)?;
        return Ok(PhotoAttachment { file_name, bytes });
    }
    let converted = TempJpeg::new();
    heic::convert_to_jpeg(photo, &converted.0).map_err(|e| match e {
        HeicError::Read(e) => PrepareError::Unreadable(e),
        other => PrepareError::Unconvertible(other),
    })?;
    let bytes =
        fs::read(&converted.0).map_err(|e| PrepareError::Unconvertible(HeicError::Write(e)))?;
    Ok(PhotoAttachment {
        file_name: Path::new(&file_name)
            .with_extension("jpg")
            .to_string_lossy()
            .into_owned(),
        bytes,
    })
}

/// A converted JPEG's path in the OS temp folder, unique to this process and
/// call, removed when dropped.
struct TempJpeg(PathBuf);

impl TempJpeg {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!(
            "{}-{}-{n}.jpg",
            env!("CARGO_PKG_NAME"),
            std::process::id()
        )))
    }
}

impl Drop for TempJpeg {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
