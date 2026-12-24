//! User-facing messages from the core, as translation keys with arguments.
//! The core never builds UI text; the shell's translation system (ticket 01)
//! turns a [`Notice`] into Indonesian or English.

use std::fmt;

/// One named argument of a [`Notice`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeArg {
    Text(String),
    /// A count: the translation system picks plural forms from it.
    Count(u64),
}

impl fmt::Display for NoticeArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoticeArg::Text(text) => f.write_str(text),
            NoticeArg::Count(count) => write!(f, "{count}"),
        }
    }
}

/// A translation key plus its named arguments, e.g.
/// `upload-result-uploaded { photos: 3, deliveries: 1 }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub key: &'static str,
    pub args: Vec<(&'static str, NoticeArg)>,
}

impl Notice {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    /// A text argument.
    pub fn arg(mut self, name: &'static str, value: impl ToString) -> Self {
        self.args.push((name, NoticeArg::Text(value.to_string())));
        self
    }

    /// A count argument, used by the translations for plural forms.
    pub fn count(mut self, name: &'static str, value: usize) -> Self {
        self.args.push((name, NoticeArg::Count(value as u64)));
        self
    }

    /// The value of argument `name` as text, if set.
    pub fn get(&self, name: &str) -> Option<String> {
        self.args
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.to_string())
    }
}

/// Untranslated, for logs and for a window without the translation system:
/// `upload-result-uploaded (photos=3, deliveries=1)`.
impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key)?;
        for (i, (name, value)) in self.args.iter().enumerate() {
            let sep = if i == 0 { " (" } else { ", " };
            write!(f, "{sep}{name}={value}")?;
        }
        if !self.args.is_empty() {
            f.write_str(")")?;
        }
        Ok(())
    }
}

/// Every key the core and the "Upload now" view can emit, with the arguments
/// each takes. Both translation catalogs must define all of them.
pub mod keys {
    /// The "Upload now" button.
    pub const UPLOAD_NOW_BUTTON: &str = "upload-now-button";
    /// Shown while a pass runs.
    pub const UPLOAD_NOW_RUNNING: &str = "upload-now-running";
    /// The pass found no Pending Photos.
    pub const UPLOAD_RESULT_NOTHING_PENDING: &str = "upload-result-nothing-pending";
    /// `photos`, `deliveries`: what the pass uploaded.
    pub const UPLOAD_RESULT_UPLOADED: &str = "upload-result-uploaded";
    /// `photos`, `deliveries`, `failed`: what the pass uploaded, and how many
    /// photos it couldn't (each reported on its own).
    pub const UPLOAD_RESULT_WITH_FAILURES: &str = "upload-result-with-failures";
    /// Discord rejected the bot token.
    pub const ERROR_UNAUTHORIZED: &str = "upload-error-unauthorized";
    /// The bot lacks a permission in the Proof Forum.
    pub const ERROR_MISSING_PERMISSION: &str = "upload-error-missing-permission";
    /// The Proof Forum (or a Customer Post in it) is gone.
    pub const ERROR_PROOF_FORUM_NOT_FOUND: &str = "upload-error-proof-forum-not-found";
    /// `detail`: Discord unreachable, rate-limited or failing.
    pub const ERROR_DISCORD_UNAVAILABLE: &str = "upload-error-discord-unavailable";
    /// `detail`: Discord answered unexpectedly.
    pub const ERROR_DISCORD_UNEXPECTED: &str = "upload-error-discord-unexpected";
    /// `path`, `detail`: the Proof Folder can't be read.
    pub const ERROR_PROOF_FOLDER_UNREADABLE: &str = "upload-error-proof-folder-unreadable";
    /// `path`, `detail`: a Proof Photo can't be read.
    pub const ERROR_PHOTO_UNREADABLE: &str = "upload-error-photo-unreadable";
    /// `path`, `detail`: a HEIC/HEIF Proof Photo can't be converted to JPEG.
    /// Reported per photo; the pass goes on.
    pub const ERROR_PHOTO_UNCONVERTIBLE: &str = "upload-error-photo-unconvertible";
    /// `path`, `detail`: the upload ledger can't be read or written.
    pub const ERROR_LEDGER: &str = "upload-error-ledger";
    /// `path`: the temporary settings file is missing.
    pub const ERROR_SETTINGS_MISSING: &str = "upload-error-settings-missing";
    /// `path`, `detail`: the temporary settings file is invalid.
    pub const ERROR_SETTINGS_INVALID: &str = "upload-error-settings-invalid";
    /// `variable`: the bot token environment variable is not set.
    pub const ERROR_TOKEN_MISSING: &str = "upload-error-token-missing";
    pub const ERROR_DELIVERY_GONE: &str = "free-space-error-delivery-gone";
    /// Responsible Staff and Courier were set on a Supplier Receipt, which
    /// takes neither.
    pub const ERROR_SUPPLIER_DETAILS: &str = "upload-error-supplier-details";

    pub const ALL: [&str; 19] = [
        UPLOAD_NOW_BUTTON,
        UPLOAD_NOW_RUNNING,
        UPLOAD_RESULT_NOTHING_PENDING,
        UPLOAD_RESULT_UPLOADED,
        UPLOAD_RESULT_WITH_FAILURES,
        ERROR_UNAUTHORIZED,
        ERROR_MISSING_PERMISSION,
        ERROR_PROOF_FORUM_NOT_FOUND,
        ERROR_DISCORD_UNAVAILABLE,
        ERROR_DISCORD_UNEXPECTED,
        ERROR_PROOF_FOLDER_UNREADABLE,
        ERROR_PHOTO_UNREADABLE,
        ERROR_PHOTO_UNCONVERTIBLE,
        ERROR_LEDGER,
        ERROR_SETTINGS_MISSING,
        ERROR_SETTINGS_INVALID,
        ERROR_TOKEN_MISSING,
        ERROR_DELIVERY_GONE,
        ERROR_SUPPLIER_DETAILS,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_key_and_arguments_untranslated() {
        let notice = Notice::new(keys::UPLOAD_RESULT_UPLOADED)
            .count("photos", 3)
            .count("deliveries", 1);
        assert_eq!(
            notice.to_string(),
            "upload-result-uploaded (photos=3, deliveries=1)"
        );
        assert_eq!(
            Notice::new(keys::ERROR_UNAUTHORIZED).to_string(),
            "upload-error-unauthorized"
        );
    }

    #[test]
    fn keys_are_unique() {
        let mut all = keys::ALL.to_vec();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), keys::ALL.len());
    }
}
