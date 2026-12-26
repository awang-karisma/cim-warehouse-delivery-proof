//! The UI-free core of Bukti Kirim (see GLOSSARY.md and the delivery-proof spec).
//! All Discord access sits behind the [`proof_forum::ProofForum`] port (ADR 0001).

pub mod activity_log;
pub mod auto_upload;
pub mod clock;
pub mod credentials;
pub mod database;
mod folder_identity;
pub mod gallery;
pub mod heic;
pub mod indonesian_date;
pub mod notice;
pub mod photo_organizer;
mod photo_preparation;
mod proof_folder;
pub mod proof_forum;
pub mod safe_fs;
pub mod settings;
pub mod setup_checks;
pub mod thumbnail;
pub mod upload_engine;
pub mod upload_ledger;
