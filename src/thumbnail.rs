//! Small previews of local photos, HEIC included, for the Photo Intake review.
//!
//! [`preview`] decodes a photo at full size (up to [`PREVIEW_SIDE`]) for the
//! zoomable preview, so a document in the photo can be read.
//! [`make`] decodes a photo the right way up and downscales it to a small
//! JPEG. It is CPU-bound (a full-size phone photo takes a few hundred
//! milliseconds), so callers run it off the UI thread. [`ThumbnailQueue`]
//! decides which photo to make next and keeps the finished ones in memory;
//! it has no threads of its own, so the caller starts each job and reports
//! back with [`ThumbnailQueue::finish`]. Nothing is written to disk.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};

use crate::heic::{self, HeicError};

/// The longest side of a thumbnail, in pixels: twice the tile it fills, so it
/// stays sharp on a scaled display.
pub const THUMBNAIL_SIDE: u32 = 240;

/// A JPEG of `path` whose longest side is at most `max_side`, the right way
/// up. HEIC and HEIF go through libheif ([`heic::decode`]); other photos get
/// their EXIF Orientation applied. Blocking: run it off the UI thread.
pub fn make(path: &Path, max_side: u32) -> Result<Vec<u8>, HeicError> {
    let image = decode(path)?;
    let small = if image.width() > max_side || image.height() > max_side {
        image.thumbnail(max_side, max_side)
    } else {
        image
    };
    heic::encode_jpeg(&small)
}

/// The longest side of a full preview, in pixels. Every GPU the app runs on
/// takes a 4096-pixel texture, and it keeps a phone photo's text sharp.
pub const PREVIEW_SIDE: u32 = 4096;

/// `path` decoded the right way up, as RGBA pixels, scaled down only when its
/// longest side is over `max_side`. Unlike [`make`] it keeps the detail, for
/// a zoomable preview. Blocking: run it off the UI thread.
pub fn preview(path: &Path, max_side: u32) -> Result<RgbaImage, HeicError> {
    let image = decode(path)?;
    let image = if image.width() > max_side || image.height() > max_side {
        image.resize(max_side, max_side, FilterType::Triangle)
    } else {
        image
    };
    Ok(image.into_rgba8())
}

fn decode(path: &Path) -> Result<DynamicImage, HeicError> {
    let heic = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(heic::is_heic_extension);
    if heic {
        return heic::decode(path);
    }
    let bytes = std::fs::read(path).map_err(HeicError::Read)?;
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(HeicError::Read)?
        .into_decoder()
        .map_err(HeicError::Decode)?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(HeicError::Decode)?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

/// Which thumbnails to make, in what order, and the ones already made.
///
/// `T` is whatever the caller keeps for a finished thumbnail (the UI keeps a
/// ready-to-draw image). A generation number tells late results of a cleared
/// queue from current ones.
pub struct ThumbnailQueue<T> {
    done: HashMap<PathBuf, Option<T>>,
    loading: HashSet<PathBuf>,
    wanted: Vec<PathBuf>,
    generation: u64,
}

impl<T> Default for ThumbnailQueue<T> {
    fn default() -> Self {
        Self {
            done: HashMap::new(),
            loading: HashSet::new(),
            wanted: Vec::new(),
            generation: 0,
        }
    }
}

/// What the queue knows about one photo's thumbnail.
#[derive(Debug, PartialEq, Eq)]
pub enum ThumbnailState<'a, T> {
    /// Not made yet, or being made.
    Pending,
    Ready(&'a T),
    /// The photo could not be decoded.
    Failed,
}

impl<T> ThumbnailQueue<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the photos to make thumbnails of, most wanted first. Finished
    /// thumbnails are kept even when their photo is no longer wanted.
    pub fn want(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        self.wanted = paths.into_iter().collect();
    }

    /// The next photo to make a thumbnail of, with the generation to report
    /// it under, while fewer than `limit` are being made. Marks it as loading.
    pub fn next(&mut self, limit: usize) -> Option<(PathBuf, u64)> {
        if self.loading.len() >= limit {
            return None;
        }
        let path = self
            .wanted
            .iter()
            .find(|path| !self.done.contains_key(*path) && !self.loading.contains(*path))?
            .clone();
        self.loading.insert(path.clone());
        Some((path, self.generation))
    }

    /// Records a finished job: `None` when the photo could not be decoded.
    /// A result from before the last [`clear`](Self::clear) is dropped.
    pub fn finish(&mut self, path: PathBuf, generation: u64, thumbnail: Option<T>) {
        if generation != self.generation {
            return;
        }
        self.loading.remove(&path);
        self.done.insert(path, thumbnail);
    }

    pub fn get(&self, path: &Path) -> ThumbnailState<'_, T> {
        match self.done.get(path) {
            Some(Some(thumbnail)) => ThumbnailState::Ready(thumbnail),
            Some(None) => ThumbnailState::Failed,
            None => ThumbnailState::Pending,
        }
    }

    /// Forgets every thumbnail, for a new set of photos: a file name in a new
    /// dump may belong to a different photo.
    pub fn clear(&mut self) {
        self.done.clear();
        self.loading.clear();
        self.wanted.clear();
        self.generation += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn hands_out_wanted_photos_in_order_up_to_the_limit() {
        let mut queue = ThumbnailQueue::<u8>::new();
        queue.want(paths(&["a", "b", "c"]));
        assert_eq!(queue.next(2), Some((PathBuf::from("a"), 0)));
        assert_eq!(queue.next(2), Some((PathBuf::from("b"), 0)));
        assert_eq!(queue.next(2), None, "two are being made");
        queue.finish("a".into(), 0, Some(1));
        assert_eq!(queue.next(2), Some((PathBuf::from("c"), 0)));
        queue.finish("b".into(), 0, None);
        queue.finish("c".into(), 0, Some(3));
        assert_eq!(queue.next(2), None, "everything is made");
        assert_eq!(queue.get(Path::new("a")), ThumbnailState::Ready(&1));
        assert_eq!(queue.get(Path::new("b")), ThumbnailState::Failed);
        assert_eq!(queue.get(Path::new("x")), ThumbnailState::Pending);
    }

    #[test]
    fn a_new_priority_goes_first_and_keeps_finished_thumbnails() {
        let mut queue = ThumbnailQueue::<u8>::new();
        queue.want(paths(&["a", "b", "c"]));
        let (a, generation) = queue.next(1).unwrap();
        queue.finish(a, generation, Some(1));
        queue.want(paths(&["c", "a", "b"]));
        assert_eq!(queue.next(1), Some((PathBuf::from("c"), 0)));
        assert_eq!(queue.get(Path::new("a")), ThumbnailState::Ready(&1));
    }

    #[test]
    fn results_from_before_a_clear_are_dropped() {
        let mut queue = ThumbnailQueue::<u8>::new();
        queue.want(paths(&["a"]));
        let (a, old) = queue.next(1).unwrap();
        queue.clear();
        queue.want(paths(&["a"]));
        let (_, new) = queue.next(1).unwrap();
        queue.finish(a.clone(), old, Some(1));
        assert_eq!(queue.get(&a), ThumbnailState::Pending);
        queue.finish(a.clone(), new, Some(2));
        assert_eq!(queue.get(&a), ThumbnailState::Ready(&2));
    }

    #[test]
    fn makes_a_small_jpeg_of_a_heic_photo() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sample.heic");
        let jpeg = make(&sample, 100).unwrap();
        let image = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((image.width(), image.height()), (100, 75));
    }

    #[test]
    fn makes_a_small_jpeg_of_a_jpeg_photo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("IMG_1.jpg");
        let big = DynamicImage::new_rgb8(800, 400);
        std::fs::write(&path, heic::encode_jpeg(&big).unwrap()).unwrap();
        let image = image::load_from_memory(&make(&path, THUMBNAIL_SIDE).unwrap()).unwrap();
        assert_eq!((image.width(), image.height()), (240, 120));
    }

    #[test]
    fn a_preview_keeps_a_photo_at_full_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("IMG_2.jpg");
        let photo = DynamicImage::new_rgb8(800, 400);
        std::fs::write(&path, heic::encode_jpeg(&photo).unwrap()).unwrap();
        let image = preview(&path, PREVIEW_SIDE).unwrap();
        assert_eq!(image.dimensions(), (800, 400));
    }

    #[test]
    fn a_preview_of_a_huge_photo_is_scaled_to_the_limit() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sample.heic");
        let image = preview(&sample, 200).unwrap();
        assert_eq!(image.dimensions(), (200, 150));
    }

    #[test]
    fn a_broken_photo_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.jpg");
        std::fs::write(&path, b"not a photo").unwrap();
        assert!(make(&path, THUMBNAIL_SIDE).is_err());
        assert!(preview(&path, PREVIEW_SIDE).is_err());
    }
}
