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
use serde::Deserialize;

use crate::clock::SystemClock;
use crate::notice::{Notice, keys};
use crate::proof_forum::discord::DiscordProofForum;
use crate::upload_engine::{EngineError, UploadEngine};

/// The environment variable holding the bot token.
pub const BOT_TOKEN_VARIABLE: &str = "BUKTI_KIRIM_DISCORD_TOKEN";

/// The app's folder name inside the OS config and data folders.
const APP_FOLDER: &str = env!("CARGO_PKG_NAME");

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub proof_folder: PathBuf,
    /// The Discord server (guild) id.
    pub server_id: String,
    /// The Proof Forum channel id.
    pub proof_forum_id: String,
    /// IANA name, e.g. `Asia/Makassar` (WITA). Defaults to the PC's own.
    #[serde(default)]
    pub time_zone: Option<String>,
}

/// `<config folder>/warehouse-delivery-proof/settings.json`.
pub fn settings_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join(APP_FOLDER)
        .join("settings.json")
}

/// `<data folder>/warehouse-delivery-proof/upload-ledger.json`, never in the Proof Folder.
pub fn ledger_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_default()
        .join(APP_FOLDER)
        .join("upload-ledger.json")
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path)
            .map_err(|_| Notice::new(keys::ERROR_SETTINGS_MISSING).arg("path", path.display()))?;
        let settings: Self = serde_json::from_slice(&bytes).map_err(|e| invalid(path, e))?;
        settings.time_zone(path)?;
        Ok(settings)
    }

    fn time_zone(&self, path: &Path) -> Result<TimeZone, EngineError> {
        match &self.time_zone {
            Some(name) => TimeZone::get(name).map_err(|e| invalid(path, e)),
            None => Ok(TimeZone::system()),
        }
    }
}

fn invalid(path: &Path, error: impl std::fmt::Display) -> EngineError {
    Notice::new(keys::ERROR_SETTINGS_INVALID)
        .arg("path", path.display())
        .arg("detail", error)
        .into()
}

/// The bot token from `lookup(BOT_TOKEN_VARIABLE)`.
pub fn bot_token(lookup: impl Fn(&str) -> Option<String>) -> Result<String, EngineError> {
    lookup(BOT_TOKEN_VARIABLE)
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| {
            Notice::new(keys::ERROR_TOKEN_MISSING)
                .arg("variable", BOT_TOKEN_VARIABLE)
                .into()
        })
}

/// The production engine: the settings file, the bot token from the
/// environment, the real Discord adapter and the ledger in the data folder.
pub fn upload_engine() -> Result<UploadEngine, EngineError> {
    let path = settings_path();
    let settings = Settings::load(&path)?;
    let token = bot_token(|name| std::env::var(name).ok())?;
    crate::activity_log::redact(&token);
    let forum = DiscordProofForum::new(&token, &settings.server_id, &settings.proof_forum_id);
    Ok(UploadEngine::new(
        settings.proof_folder.clone(),
        Arc::new(forum),
        ledger_path(),
        Arc::new(SystemClock::new(settings.time_zone(&path)?)),
    ))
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
                proof_forum_id: "2".into(),
                time_zone: Some("Asia/Makassar".into()),
            }
        );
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
    fn the_bot_token_comes_from_the_environment() {
        let token = bot_token(|name| (name == BOT_TOKEN_VARIABLE).then(|| "abc".into()));
        assert_eq!(token.unwrap(), "abc");
        for missing in [None, Some(" ".to_owned())] {
            let error = bot_token(|_| missing.clone()).unwrap_err();
            assert_eq!(error.notice().key, keys::ERROR_TOKEN_MISSING);
            assert_eq!(
                error.notice().get("variable").as_deref(),
                Some(BOT_TOKEN_VARIABLE)
            );
        }
    }
}
