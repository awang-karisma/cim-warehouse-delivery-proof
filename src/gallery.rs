//! The Delivery gallery's logic, with no GPUI: which Proof Photos a Delivery
//! has in Discord, and their bytes for display. Each uploaded photo's message
//! is fetched through the Proof Forum port, which hands out a fresh
//! attachment address every time (the old ones expire), and the photo is
//! downloaded from it. A deleted message or attachment makes the photo
//! [`PhotoState::Missing`], not an error. Bytes are kept in memory only, for
//! display: nothing is written to disk, let alone to the Proof Folder
//! (ADR 0002).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jiff::civil::Date;

use crate::proof_forum::{AttachmentId, MessageId, ProofForum, ProofForumError};
use crate::upload_ledger::{UploadLedger, UploadNamespace};

/// What the gallery shows for one uploaded Proof Photo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GalleryPhoto {
    pub attachment_id: AttachmentId,
    pub file_name: String,
    pub state: PhotoState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoState {
    /// The photo's bytes, as Discord holds them.
    Ready(Arc<Vec<u8>>),
    /// The message or attachment no longer exists in Discord.
    Missing,
}

/// Why the gallery could not be built; the photos are not shown as missing.
#[derive(Debug)]
pub enum GalleryError {
    Ledger(std::io::Error),
    Forum(ProofForumError),
}

impl std::fmt::Display for GalleryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ledger(error) => write!(f, "the upload ledger could not be read: {error}"),
            Self::Forum(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for GalleryError {}

/// Photos already downloaded this session, so reopening a Delivery asks
/// Discord for nothing. Shared between galleries.
#[derive(Default)]
pub struct ImageCache {
    images: Mutex<HashMap<AttachmentId, Arc<Vec<u8>>>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn get(&self, id: &AttachmentId) -> Option<Arc<Vec<u8>>> {
        self.images
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
    }

    fn insert(&self, id: AttachmentId, bytes: Arc<Vec<u8>>) {
        self.images
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, bytes);
    }
}

/// The uploaded photos of the Delivery of `name` on `delivery_date`, in
/// upload order. Blocking: run it off the UI thread.
pub fn load(
    forum: &dyn ProofForum,
    ledger: &UploadLedger,
    cache: &ImageCache,
    namespace: UploadNamespace,
    name: &str,
    delivery_date: Date,
) -> Result<Vec<GalleryPhoto>, GalleryError> {
    let listed = ledger
        .delivery_photos(namespace, name, delivery_date)
        .map_err(GalleryError::Ledger)?;
    let current_post = ledger
        .archive_post(namespace, name)
        .map_err(GalleryError::Ledger)?;
    // One fetch per message, however many photos it carries.
    let mut messages: HashMap<MessageId, Option<crate::proof_forum::FetchedMessage>> =
        HashMap::new();
    let mut photos = Vec::new();
    for photo in listed {
        let state = if let Some(bytes) = cache.get(&photo.attachment_id) {
            PhotoState::Ready(bytes)
        } else if let Some(post) = photo.post_id.as_ref().or(current_post.as_ref()) {
            if !messages.contains_key(&photo.message_id) {
                let fetched = match forum.fetch_message(post, &photo.message_id) {
                    Ok(fetched) => fetched,
                    // The whole Customer Post is gone.
                    Err(ProofForumError::NotFound) => None,
                    Err(error) => return Err(GalleryError::Forum(error)),
                };
                messages.insert(photo.message_id.clone(), fetched);
            }
            let attachment = messages[&photo.message_id]
                .as_ref()
                .and_then(|m| m.attachments.iter().find(|a| a.id == photo.attachment_id));
            match attachment {
                None => PhotoState::Missing,
                Some(attachment) => match forum
                    .download_attachment(&attachment.url)
                    .map_err(GalleryError::Forum)?
                {
                    Some(bytes) => {
                        let bytes = Arc::new(bytes);
                        cache.insert(photo.attachment_id.clone(), bytes.clone());
                        PhotoState::Ready(bytes)
                    }
                    None => PhotoState::Missing,
                },
            }
        } else {
            PhotoState::Missing
        };
        photos.push(GalleryPhoto {
            attachment_id: photo.attachment_id,
            file_name: photo.file_name,
            state,
        });
    }
    Ok(photos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof_forum::PhotoAttachment;
    use crate::proof_forum::fake::FakeProofForum;
    use crate::upload_ledger::UploadedPhoto;
    use jiff::civil::date;

    const CUSTOMER: &str = "Puskesmas Ubung";

    struct Fixture {
        _dir: tempfile::TempDir,
        forum: FakeProofForum,
        ledger: UploadLedger,
        post: crate::proof_forum::CustomerPostId,
        cache: ImageCache,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let forum = FakeProofForum::new();
            let mut ledger = UploadLedger::open(&dir.path().join("ledger.sqlite3")).unwrap();
            let post = forum.create_customer_post(CUSTOMER, CUSTOMER).unwrap().id;
            ledger.record_customer_post(CUSTOMER, &post).unwrap();
            Self {
                _dir: dir,
                forum,
                ledger,
                post,
                cache: ImageCache::new(),
            }
        }

        /// Uploads one message carrying `files`, and records it in the ledger.
        fn upload(&mut self, files: &[&str]) -> crate::proof_forum::PostedMessage {
            let photos: Vec<_> = files
                .iter()
                .map(|name| PhotoAttachment {
                    file_name: (*name).into(),
                    bytes: format!("bytes of {name}").into_bytes(),
                })
                .collect();
            let posted = self
                .forum
                .post_message(&self.post, "17 Desember 2026", &photos)
                .unwrap();
            let recorded: Vec<_> = files
                .iter()
                .zip(&posted.attachment_ids)
                .map(|(name, attachment_id)| UploadedPhoto {
                    customer: CUSTOMER.into(),
                    delivery_date: date(2026, 12, 17),
                    content_hash: format!("hash-{name}"),
                    message_id: posted.message_id.clone(),
                    attachment_id: attachment_id.clone(),
                    local_path: format!("{CUSTOMER}/2026-12-17/{name}").into(),
                })
                .collect();
            self.ledger.record_uploaded(&recorded).unwrap();
            posted
        }

        fn load(&self) -> Result<Vec<GalleryPhoto>, GalleryError> {
            load(
                &self.forum,
                &self.ledger,
                &self.cache,
                UploadNamespace::Customer,
                CUSTOMER,
                date(2026, 12, 17),
            )
        }
    }

    fn states(photos: &[GalleryPhoto]) -> Vec<(&str, Option<&[u8]>)> {
        photos
            .iter()
            .map(|p| match &p.state {
                PhotoState::Ready(bytes) => (p.file_name.as_str(), Some(bytes.as_slice())),
                PhotoState::Missing => (p.file_name.as_str(), None),
            })
            .collect()
    }

    #[test]
    fn shows_the_uploaded_photos_from_discord_in_upload_order() {
        let mut f = Fixture::new();
        f.upload(&["a.jpg", "b.jpg"]);
        f.upload(&["c.jpg"]);

        let photos = f.load().unwrap();

        assert_eq!(
            states(&photos),
            [
                ("a.jpg", Some(&b"bytes of a.jpg"[..])),
                ("b.jpg", Some(&b"bytes of b.jpg"[..])),
                ("c.jpg", Some(&b"bytes of c.jpg"[..])),
            ]
        );
    }

    #[test]
    fn expired_attachment_addresses_are_refreshed_through_the_message() {
        let mut f = Fixture::new();
        f.upload(&["a.jpg"]);
        f.forum.expire_attachment_urls();

        let photos = f.load().unwrap();

        assert_eq!(states(&photos), [("a.jpg", Some(&b"bytes of a.jpg"[..]))]);
    }

    #[test]
    fn a_deleted_message_shows_its_photos_as_missing() {
        let mut f = Fixture::new();
        let gone = f.upload(&["a.jpg", "b.jpg"]);
        f.upload(&["c.jpg"]);
        f.forum.delete_message(&f.post, &gone.message_id);

        let photos = f.load().unwrap();

        assert_eq!(
            states(&photos),
            [
                ("a.jpg", None),
                ("b.jpg", None),
                ("c.jpg", Some(&b"bytes of c.jpg"[..])),
            ]
        );
    }

    #[test]
    fn a_deleted_attachment_shows_only_that_photo_as_missing() {
        let mut f = Fixture::new();
        let posted = f.upload(&["a.jpg", "b.jpg"]);
        f.forum
            .delete_attachment(&f.post, &posted.message_id, &posted.attachment_ids[0]);

        let photos = f.load().unwrap();

        assert_eq!(
            states(&photos),
            [("a.jpg", None), ("b.jpg", Some(&b"bytes of b.jpg"[..]))]
        );
    }

    #[test]
    fn a_failing_discord_is_an_error_not_missing_photos() {
        let mut f = Fixture::new();
        f.upload(&["a.jpg"]);
        f.forum
            .fail_next_call(ProofForumError::Unavailable("offline".into()));

        assert!(matches!(
            f.load(),
            Err(GalleryError::Forum(ProofForumError::Unavailable(_)))
        ));
    }

    #[test]
    fn photos_shown_once_are_not_asked_of_discord_again() {
        let mut f = Fixture::new();
        f.upload(&["a.jpg"]);
        f.load().unwrap();
        f.forum
            .fail_next_call(ProofForumError::Unavailable("offline".into()));

        let photos = f.load().unwrap();

        assert_eq!(states(&photos), [("a.jpg", Some(&b"bytes of a.jpg"[..]))]);
    }

    #[test]
    fn a_delivery_without_uploads_has_an_empty_gallery() {
        let f = Fixture::new();
        assert!(f.load().unwrap().is_empty());
    }
}
