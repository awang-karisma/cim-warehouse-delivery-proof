//! Temporary settings until the setup wizard (ticket 09): a JSON file in the
//! app's config folder, and the bot token from an environment variable.
//!
//! `<config folder>/warehouse-delivery-proof/settings.json`:
//!
//! ```json
//! {
//!   "proof_folder": "C:\\Users\\Kantor\\Bukti Kirim",
//!   "server_id": "123456789012345678",
//!   "proof_forum_id": "234567890123456789",
//!   "time_zone": "Asia/Makassar"
//! }
//! ```
//!
//! `time_zone` is optional and defaults to the PC's own.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

use crate::clock::SystemClock;
use crate::notice::{Notice, keys};
use crate::proof_forum::discord::DiscordProofForum;
use crate::upload_engine::{EngineError, UploadEngine};

/// The app's folder name inside the OS config and data folders.
const APP_FOLDER: &str = env!("CARGO_PKG_NAME");

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub proof_folder: PathBuf,
    /// The Discord server (guild) id.
    pub server_id: String,
    /// The Discord category containing the Proof Forum, when selected.
    #[serde(default)]
    pub category_id: Option<String>,
    /// The Proof Forum channel id.
    pub proof_forum_id: String,
    /// IANA name, e.g. `Asia/Makassar` (WITA). Defaults to the PC's own.
    #[serde(default)]
    pub time_zone: Option<String>,
    #[serde(default = "default_start_on_boot")]
    pub start_on_boot: bool,
    #[serde(default)]
    pub photo_intake: PhotoIntakeSettings,
    /// Optional supplier receipt archive. Customer-only installs leave this unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<SupplierSettings>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SupplierSettings {
    pub supplier_folder: PathBuf,
    /// A distinct forum channel on the same Discord server.
    pub supplier_proof_forum_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhotoIntakeSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intake_folder: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicates_folder: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holding_folder: Option<PathBuf>,
    pub rolling_gap_minutes: u64,
}

impl Default for PhotoIntakeSettings {
    fn default() -> Self {
        Self {
            intake_folder: None,
            duplicates_folder: None,
            holding_folder: None,
            rolling_gap_minutes: 30,
        }
    }
}

fn default_start_on_boot() -> bool {
    true
}

/// `<config folder>/warehouse-delivery-proof/settings.json`.
pub fn settings_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join(APP_FOLDER)
        .join("settings.json")
}

/// `<data folder>/warehouse-delivery-proof/warehouse-delivery-proof.sqlite3`,
/// never in the Proof Folder. Holds the upload ledger (see `database`).
pub fn database_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_default()
        .join(APP_FOLDER)
        .join(crate::database::FILE_NAME)
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path)
            .map_err(|_| Notice::new(keys::ERROR_SETTINGS_MISSING).arg("path", path.display()))?;
        let settings: Self = serde_json::from_slice(&bytes).map_err(|e| invalid(path, e))?;
        settings.time_zone(path)?;
        settings.validate_supplier(path)?;
        Ok(settings)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        std::fs::write(path, bytes).map_err(|error| error.to_string())
    }

    fn time_zone(&self, path: &Path) -> Result<TimeZone, EngineError> {
        match &self.time_zone {
            Some(name) => TimeZone::get(name).map_err(|e| invalid(path, e)),
            None => Ok(TimeZone::system()),
        }
    }

    fn validate_supplier(&self, path: &Path) -> Result<(), EngineError> {
        let Some(supplier) = &self.supplier else {
            return Ok(());
        };
        if supplier.supplier_folder.as_os_str().is_empty()
            || supplier.supplier_proof_forum_id.trim().is_empty()
            || supplier.supplier_folder == self.proof_folder
            || supplier.supplier_proof_forum_id.trim() == self.proof_forum_id.trim()
        {
            return Err(invalid(
                path,
                "supplier folder and forum must be configured and distinct",
            ));
        }
        Ok(())
    }
}

fn invalid(path: &Path, error: impl std::fmt::Display) -> EngineError {
    Notice::new(keys::ERROR_SETTINGS_INVALID)
        .arg("path", path.display())
        .arg("detail", error)
        .into()
}

/// Reads the token from the OS credential store. There is deliberately no
/// environment fallback in production.
pub fn stored_bot_token(
    store: &dyn crate::credentials::CredentialStore,
) -> Result<String, EngineError> {
    match store.get() {
        Ok(Some(token)) if !token.trim().is_empty() => Ok(token),
        Ok(Some(_)) | Ok(None) => Err(Notice::new(keys::ERROR_TOKEN_MISSING)
            .arg("variable", "credential store")
            .into()),
        Err(detail) => Err(Notice::new(keys::ERROR_TOKEN_MISSING)
            .arg("variable", format!("credential store ({detail})"))
            .into()),
    }
}

/// Whether settings and credentials are complete enough to start uploads.
pub fn is_complete(settings: &Settings, store: &dyn crate::credentials::CredentialStore) -> bool {
    !settings.proof_folder.as_os_str().is_empty()
        && !settings.server_id.trim().is_empty()
        && !settings.proof_forum_id.trim().is_empty()
        && store
            .get()
            .ok()
            .flatten()
            .is_some_and(|token| !token.trim().is_empty())
}

/// The production engine: settings, the OS credential store, the real Discord
/// adapter and the ledger.
pub fn upload_engine() -> Result<UploadEngine, EngineError> {
    let path = settings_path();
    let settings = Settings::load(&path)?;
    let store = crate::credentials::KeyringCredentialStore;
    let token = stored_bot_token(&store)?;
    crate::activity_log::redact(&token);
    let forum = DiscordProofForum::new(&token, &settings.server_id, &settings.proof_forum_id);
    Ok(UploadEngine::new(
        settings.proof_folder.clone(),
        Arc::new(forum),
        database_path(),
        Arc::new(SystemClock::new(settings.time_zone(&path)?)),
    ))
}

/// Builds the optional Supplier receipt engine. Customer-only installations
/// return `Ok(None)` and never need supplier folders or Discord permissions.
pub fn supplier_upload_engine() -> Result<Option<UploadEngine>, EngineError> {
    let path = settings_path();
    let settings = Settings::load(&path)?;
    let Some(supplier) = settings.supplier.as_ref() else {
        return Ok(None);
    };
    let store = crate::credentials::KeyringCredentialStore;
    let token = stored_bot_token(&store)?;
    crate::activity_log::redact(&token);
    let forum = DiscordProofForum::new(&token, &settings.server_id, &settings.proof_forum_id)
        .with_supplier_forum(&supplier.supplier_proof_forum_id);
    Ok(Some(UploadEngine::new_supplier(
        supplier.supplier_folder.clone(),
        Arc::new(forum),
        database_path(),
        Arc::new(SystemClock::new(settings.time_zone(&path)?)),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(content: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, content).unwrap();
        (dir, path)
    }

    #[test]
    fn loads_the_settings_file() {
        let (_dir, path) = write(
            r#"{"proof_folder": "/srv/bukti", "server_id": "1", "proof_forum_id": "2",
                "time_zone": "Asia/Makassar"}"#,
        );
        assert_eq!(
            Settings::load(&path).unwrap(),
            Settings {
                proof_folder: "/srv/bukti".into(),
                server_id: "1".into(),
                category_id: None,
                proof_forum_id: "2".into(),
                time_zone: Some("Asia/Makassar".into()),
                start_on_boot: true,
                photo_intake: PhotoIntakeSettings::default(),
                supplier: None,
            }
        );
    }

    #[test]
    fn loads_saved_category_and_disabled_start_on_boot() {
        let (_dir, path) = write(
            r#"{"proof_folder":"/srv/bukti","server_id":"1","category_id":"1a","proof_forum_id":"2","start_on_boot":false}"#,
        );
        let settings = Settings::load(&path).unwrap();
        assert_eq!(settings.category_id.as_deref(), Some("1a"));
        assert!(!settings.start_on_boot);
    }

    #[test]
    fn a_missing_file_is_a_message_key() {
        let dir = tempfile::tempdir().unwrap();
        let error = Settings::load(&dir.path().join("settings.json")).unwrap_err();
        assert_eq!(error.notice().key, keys::ERROR_SETTINGS_MISSING);
    }

    #[test]
    fn invalid_settings_are_a_message_key() {
        for content in [
            "{",
            r#"{"proof_folder": "/srv/bukti", "server_id": "1"}"#,
            r#"{"proof_folder": "/x", "server_id": "1", "proof_forum_id": "2", "time_zone": "Mars/Olympus"}"#,
            r#"{"proof_folder": "/x", "server_id": "1", "proof_forum_id": "2", "typo": 1}"#,
        ] {
            let (_dir, path) = write(content);
            let error = Settings::load(&path).unwrap_err();
            assert_eq!(
                error.notice().key,
                keys::ERROR_SETTINGS_INVALID,
                "{content}"
            );
        }
    }

    #[test]
    fn incomplete_settings_or_missing_credentials_require_setup() {
        use crate::credentials::{CredentialStore, MemoryCredentialStore};
        let (_dir, path) =
            write(r#"{"proof_folder":"/srv/bukti","server_id":"1","proof_forum_id":"2"}"#);
        let mut settings = Settings::load(&path).unwrap();
        let store = MemoryCredentialStore::new();
        assert!(!is_complete(&settings, &store));
        store.set("test-token").unwrap();
        assert!(is_complete(&settings, &store));
        settings.proof_forum_id.clear();
        assert!(!is_complete(&settings, &store));
    }
}
