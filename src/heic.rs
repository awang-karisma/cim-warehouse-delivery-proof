//! HEIC/HEIF → JPEG conversion through native libheif (`libheif-rs` image hooks).
//!
//! Used by the `--heic-only` smoke test now, and by photo preparation before upload later.
//! Decoding is CPU-bound (about 240 ms for a 4000×3000 photo): call it off the UI thread.

use std::fmt;
use std::io;
use std::path::Path;
use std::sync::Once;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageError, ImageReader};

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

/// Decodes an image file, detecting the format from its content rather than its extension.
pub fn decode(input: &Path) -> Result<DynamicImage, HeicError> {
    register_libheif_hooks();
    ImageReader::open(input)
        .and_then(ImageReader::with_guessed_format)
        .map_err(HeicError::Read)?
        .decode()
        .map_err(HeicError::Decode)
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
    fn a_missing_file_is_a_read_error() {
        let missing =
            std::env::temp_dir().join(format!("bukti-kirim-missing-{}.heic", std::process::id()));
        assert!(matches!(
            convert_to_jpeg(&missing, &missing.with_extension("jpg")),
            Err(HeicError::Read(_))
        ));
    }
}
