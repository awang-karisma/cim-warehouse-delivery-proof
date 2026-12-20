//! HEIC/HEIF → JPEG conversion through native libheif (`libheif-rs` image hooks).
//!
//! Used by photo preparation before upload and by the `--heic-only` smoke test.
//! Decoding is CPU-bound (about 240 ms for a 4000×3000 photo): call it off the UI thread.
//!
//! Decoded photos come out the right way up. libheif applies the HEIF rotation and
//! mirror properties (`irot`, `imir`), which is how phones record orientation; the
//! HEIF spec says to ignore the EXIF Orientation tag then, and iPhones leave it set,
//! so applying it too would rotate twice. Only a file with no such property gets its
//! EXIF Orientation applied.

use std::fmt;
use std::io::{self, Cursor};
use std::path::Path;
use std::sync::Once;

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageError, ImageReader};
use libheif_rs::HeifContext;

/// JPEG quality for converted Proof Photos.
pub const JPEG_QUALITY: u8 = 85;

/// Why a conversion failed.
#[derive(Debug)]
pub enum HeicError {
    /// The input couldn't be opened or read.
    Read(io::Error),
    /// The input isn't a decodable image (corrupt, unsupported, or libheif failed).
    Decode(ImageError),
    /// The JPEG couldn't be encoded.
    Encode(ImageError),
    /// The JPEG couldn't be written.
    Write(io::Error),
}

impl fmt::Display for HeicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "cannot read input: {e}"),
            Self::Decode(e) => write!(f, "cannot decode input: {e}"),
            Self::Encode(e) => write!(f, "cannot encode JPEG: {e}"),
            Self::Write(e) => write!(f, "cannot write JPEG: {e}"),
        }
    }
}

impl std::error::Error for HeicError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(e) | Self::Write(e) => Some(e),
            Self::Decode(e) | Self::Encode(e) => Some(e),
        }
    }
}

/// Lets `image` read HEIC/HEIF/AVIF through libheif. Idempotent.
fn register_libheif_hooks() {
    static HOOKS: Once = Once::new();
    HOOKS.call_once(libheif_rs::integration::image::register_all_decoding_hooks);
}

/// Whether a file name has a HEIC or HEIF extension, in any case.
pub fn is_heic_file_name(file_name: &str) -> bool {
    file_name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| is_heic_extension(extension))
}

pub(crate) fn is_heic_extension(extension: &str) -> bool {
    ["heic", "heif"]
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
}

/// Decodes an image file the right way up (see the module docs), detecting the
/// format from its content rather than its extension.
pub fn decode(input: &Path) -> Result<DynamicImage, HeicError> {
    register_libheif_hooks();
    let bytes = std::fs::read(input).map_err(HeicError::Read)?;
    let mut image = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(HeicError::Read)?
        .decode()
        .map_err(HeicError::Decode)?;
    if !has_rotation_or_mirror(&bytes)
        && let Some(orientation) = exif_orientation(&bytes)
    {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

/// The EXIF Orientation of a HEIF file's primary image, if it has one.
fn exif_orientation(heif: &[u8]) -> Option<Orientation> {
    let context = HeifContext::read_from_bytes(heif).ok()?;
    let handle = context.primary_image_handle().ok()?;
    let mut ids = [0; 4];
    let count = handle.metadata_block_ids(&mut ids, b"Exif");
    ids[..count].iter().find_map(|&id| {
        let exif = handle.metadata(id).ok()?;
        // A HEIF Exif item starts with the offset of the TIFF header after these 4 bytes.
        let offset = u32::from_be_bytes(exif.get(..4)?.try_into().ok()?) as usize;
        Orientation::from_exif_chunk(exif.get(4 + offset..)?)
    })
}

/// Whether a HEIF file has a rotation or mirror property (`irot`, `imir`) in its
/// `meta/iprp/ipco` box. Properties of every item count, not only the primary
/// image's: in a camera photo the thumbnail carries the same ones.
fn has_rotation_or_mirror(heif: &[u8]) -> bool {
    let properties = child_box(heif, b"meta")
        .and_then(|meta| meta.get(4..)) // FullBox: version and flags
        .and_then(|meta| child_box(meta, b"iprp"))
        .and_then(|iprp| child_box(iprp, b"ipco"));
    properties.is_some_and(|ipco| boxes(ipco).any(|(kind, _)| kind == *b"irot" || kind == *b"imir"))
}

/// The payload of the first ISO-BMFF box of type `kind` among `data`'s boxes.
fn child_box<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data)
        .find(|(k, _)| k == kind)
        .map(|(_, payload)| payload)
}

/// The ISO-BMFF boxes laid out one after another in `data`, as (type, payload).
/// Stops at the first malformed box.
fn boxes(mut data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let size = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as u64;
        let kind: [u8; 4] = data.get(4..8)?.try_into().ok()?;
        let (header, size) = match size {
            0 => (8, data.len() as u64),
            1 => (16, u64::from_be_bytes(data.get(8..16)?.try_into().ok()?)),
            size => (8, size),
        };
        let size = usize::try_from(size).ok()?;
        let payload = data.get(header..size)?;
        data = &data[size..];
        Some((kind, payload))
    })
}

/// Encodes an image as an RGB JPEG at [`JPEG_QUALITY`].
pub fn encode_jpeg(image: &DynamicImage) -> Result<Vec<u8>, HeicError> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&image.to_rgb8())
        .map_err(HeicError::Encode)?;
    Ok(jpeg)
}

/// Converts `input` (HEIC/HEIF) to a JPEG at `output`, returning the decoded image's
/// dimensions. `output` is written only once the whole JPEG is encoded, and `input`
/// is never modified.
pub fn convert_to_jpeg(input: &Path, output: &Path) -> Result<(u32, u32), HeicError> {
    let image = decode(input)?;
    let jpeg = encode_jpeg(&image)?;
    std::fs::write(output, jpeg).map_err(HeicError::Write)?;
    Ok((image.width(), image.height()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// `assets/sample.heic`: 320×240, 8-bit 4:2:0, made with `heif-enc` from a synthetic image.
    fn sample() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sample.heic")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("bukti-kirim-heic-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn converts_the_sample_to_a_jpeg() {
        let dir = temp_dir("sample");
        let output = dir.join("sample.jpg");
        let original = std::fs::read(sample()).unwrap();

        assert_eq!(convert_to_jpeg(&sample(), &output).unwrap(), (320, 240));

        let jpeg = ImageReader::open(&output)
            .unwrap()
            .with_guessed_format()
            .unwrap();
        assert_eq!(jpeg.format(), Some(image::ImageFormat::Jpeg));
        let decoded = jpeg.decode().unwrap();
        assert_eq!((decoded.width(), decoded.height()), (320, 240));
        assert_eq!(
            std::fs::read(sample()).unwrap(),
            original,
            "input must be untouched"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_corrupt_file_fails_without_writing_output() {
        let dir = temp_dir("corrupt");
        let input = dir.join("broken.heic");
        let output = dir.join("broken.jpg");
        // A HEIC header followed by garbage.
        let mut bytes = std::fs::read(sample()).unwrap();
        bytes.truncate(64);
        std::fs::write(&input, bytes).unwrap();

        assert!(matches!(
            convert_to_jpeg(&input, &output),
            Err(HeicError::Decode(_))
        ));
        assert!(!output.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn heic_and_heif_extensions_in_any_case() {
        for name in ["a.heic", "a.HEIC", "a.heif", "a.Heif", "IMG 1.jpg.heic"] {
            assert!(is_heic_file_name(name), "{name}");
        }
        for name in ["a.jpg", "heic", "a.heic.jpg", "a.hei", "a.heics"] {
            assert!(!is_heic_file_name(name), "{name}");
        }
    }

    #[test]
    fn walks_nested_boxes_and_stops_at_malformed_ones() {
        let boxed = |kind: &[u8; 4], payload: &[u8]| {
            let mut b = ((8 + payload.len()) as u32).to_be_bytes().to_vec();
            b.extend_from_slice(kind);
            b.extend_from_slice(payload);
            b
        };
        let ipco = boxed(
            b"ipco",
            &[boxed(b"ispe", &[0; 4]), boxed(b"irot", &[1])].concat(),
        );
        let meta = boxed(b"meta", &[&[0; 4][..], &boxed(b"iprp", &ipco)].concat());
        let file = [boxed(b"ftyp", b"heic"), meta].concat();
        assert!(has_rotation_or_mirror(&file));

        let plain = boxed(b"ipco", &boxed(b"ispe", &[0; 4]));
        let meta = boxed(b"meta", &[&[0; 4][..], &boxed(b"iprp", &plain)].concat());
        assert!(!has_rotation_or_mirror(
            &[boxed(b"ftyp", b"heic"), meta].concat()
        ));

        assert!(!has_rotation_or_mirror(b""));
        assert!(!has_rotation_or_mirror(&[
            0, 0, 0, 200, b'm', b'e', b't', b'a'
        ]));
        assert!(!has_rotation_or_mirror(&[
            0, 0, 0, 3, b'm', b'e', b't', b'a'
        ]));
    }

    #[test]
    fn a_missing_file_is_a_read_error() {
        let missing =
            std::env::temp_dir().join(format!("bukti-kirim-missing-{}.heic", std::process::id()));
        assert!(matches!(
            convert_to_jpeg(&missing, &missing.with_extension("jpg")),
            Err(HeicError::Read(_))
        ));
    }
}
