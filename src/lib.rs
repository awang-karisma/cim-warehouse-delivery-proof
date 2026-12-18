//! The UI-free core of Bukti Kirim (see GLOSSARY.md and the delivery-proof spec).
//! The window calls only [`upload_engine::UploadEngine`]; all Discord access sits
//! behind the [`proof_forum::ProofForum`] port (ADR 0001).

pub mod activity_log;
pub mod clock;
pub mod credentials;
pub mod database;
pub mod heic;
pub mod indonesian_date;
pub mod notice;
mod photo_preparation;
mod proof_folder;
pub mod proof_forum;
pub mod settings;
pub mod upload_engine;
mod upload_ledger;
