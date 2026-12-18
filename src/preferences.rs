//! Staff's display preferences, kept in `preferences.toml` in the app's config
//! folder. For now that is only the language; a missing or unreadable file
//! means "no choice made yet", so the app falls back to the computer's language.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::{Language, Message};

const FILE_NAME: &str = "preferences.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// The language staff chose; `None` until they choose one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
}

/// Saving failed; shown to staff through the translation system.
#[derive(Debug)]
pub struct SaveError(io::Error);

impl SaveError {
    pub fn message(&self) -> Message {
        Message::new("error-preferences-save").arg("detail", self.0.to_string())
    }
}

/// `preferences.toml` in the app's config folder.
pub fn default_path() -> Option<PathBuf> {
    crate::paths::config_dir().map(|dir| dir.join(FILE_NAME))
}

impl Preferences {
    /// Reads the file; defaults if it is missing, unreadable or invalid, and
    /// ignores a language this build doesn't know.
    pub fn load(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                eprintln!("preferences: cannot read {}: {e}", path.display());
                return Self::default();
            }
        };
        let table: toml::Table = match toml::from_str(&text) {
            Ok(table) => table,
            Err(e) => {
                eprintln!("preferences: {} is not valid TOML: {e}", path.display());
                return Self::default();
            }
        };
        Self {
            language: table
                .get("language")
                .and_then(|value| value.clone().try_into().ok()),
        }
    }

    /// Writes the file, creating the config folder if needed. Writes a temporary
    /// file first and renames it, so a crash never leaves a half-written file.
    pub fn save(&self, path: &Path) -> Result<(), SaveError> {
        let text = toml::to_string(self).map_err(|e| SaveError(io::Error::other(e)))?;
        let write = || {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("toml.tmp");
            std::fs::write(&tmp, text)?;
            std::fs::rename(&tmp, path)
        };
        write().map_err(SaveError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_means_no_choice_yet() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Preferences::load(&dir.path().join("preferences.toml")),
            Preferences::default()
        );
    }

    #[test]
    fn chosen_language_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("preferences.toml");
        for language in Language::ALL {
            let prefs = Preferences {
                language: Some(language),
            };
            prefs.save(&path).unwrap();
            assert_eq!(Preferences::load(&path), prefs);
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "language = \"en\"\n"
        );
    }

    #[test]
    fn invalid_file_or_unknown_language_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.toml");
        for text in ["not toml at all [", "language = \"fr\"", "language = 3"] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(Preferences::load(&path), Preferences::default(), "{text}");
        }
    }

    #[test]
    fn save_error_is_a_translatable_message() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the config folder should be makes the save fail.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, "").unwrap();
        let err = Preferences::default()
            .save(&blocker.join("preferences.toml"))
            .unwrap_err();
        let message = err.message();
        assert_eq!(message.key(), "error-preferences-save");
        assert_eq!(message.args().len(), 1);
    }
}
