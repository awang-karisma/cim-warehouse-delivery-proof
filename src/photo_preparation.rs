//! Photo preparation: turns a Pending Photo into the attachment that is
//! uploaded. JPEG and PNG go up unchanged; HEIC/HEIF, which Discord doesn't
//! preview, is converted the right way up to a quality-85 JPEG in the OS temp
//! folder, never next to or over the original. Decoding is CPU-bound: the
//! engine runs it on the caller's thread, which is never the UI thread.
//! A photo bigger than the upload limit is downscaled and re-encoded to JPEG
//! in memory until it fits; the original file is only ever read.

use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::heic::{self, HeicError};
use crate::proof_forum::PhotoAttachment;

/// Why a photo couldn't be prepared.
#[derive(Debug)]
pub enum PrepareError {
    /// The original couldn't be read.
    Unreadable(io::Error),
    /// A HEIC/HEIF couldn't be decoded or converted.
    Unconvertible(HeicError),
    /// The photo is over the size limit and couldn't be shrunk to fit.
    Unshrinkable(String),
}

impl std::fmt::Display for PrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(e) => e.fmt(f),
            Self::Unconvertible(e) => e.fmt(f),
            Self::Unshrinkable(detail) => f.write_str(detail),
        }
    }
}

/// JPEG quality of a shrunk photo.
const SHRUNK_QUALITY: u8 = 85;
/// Below this many pixels on the longer side a photo is no longer a proof.
const MIN_LONG_SIDE: u32 = 320;

/// The attachment to upload for `photo`, named like the original (with a
/// `.jpg` extension when converted or shrunk), at most `max_bytes` long.
pub fn prepare(photo: &Path, max_bytes: u64) -> Result<PhotoAttachment, PrepareError> {
    let attachment = convert(photo)?;
    if attachment.bytes.len() as u64 <= max_bytes {
        return Ok(attachment);
    }
    shrink(attachment, max_bytes)
}

/// Scales the picture down by a quarter at a time, re-encoding to JPEG, until
/// the result fits.
fn shrink(attachment: PhotoAttachment, max_bytes: u64) -> Result<PhotoAttachment, PrepareError> {
    let name = &attachment.file_name;
    let unreadable = |e: image::ImageError| {
        PrepareError::Unshrinkable(format!("{name} is too big and can't be read: {e}"))
    };
    let mut decoder = ImageReader::new(Cursor::new(&attachment.bytes))
        .with_guessed_format()
        .map_err(|e| unreadable(e.into()))?
        .into_decoder()
        .map_err(unreadable)?;
    // Keep the photo the right way up now that the EXIF tag won't survive.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    picture.apply_orientation(orientation);
    let file_name = Path::new(name)
        .with_extension("jpg")
        .to_string_lossy()
        .into_owned();
    loop {
        let (width, height) = (picture.width() * 3 / 4, picture.height() * 3 / 4);
        if width.max(height) < MIN_LONG_SIDE {
            return Err(PrepareError::Unshrinkable(format!(
                "{name} doesn't fit in {max_bytes} bytes even when small"
            )));
        }
        picture = picture.resize_exact(width, height, FilterType::Triangle);
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, SHRUNK_QUALITY)
            .encode_image(&picture.to_rgb8())
            .map_err(|e| PrepareError::Unshrinkable(format!("{name}: {e}")))?;
        if bytes.len() as u64 <= max_bytes {
            return Ok(PhotoAttachment { file_name, bytes });
        }
    }
}

fn convert(photo: &Path) -> Result<PhotoAttachment, PrepareError> {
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
