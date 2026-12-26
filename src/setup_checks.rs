//! The checks first setup and Pengaturan run before they save anything: the
//! bot token, the server, the Proof Forum and the Supplier Proof Forum and the
//! bot's permissions in both, and the folders. They go through the
//! [`SetupForum`] port, so they run against the fake Proof Forum in tests.
//!
//! [`save_discord_connection`] is the Discord section's Simpan: it checks
//! everything first and writes nothing, neither settings nor token, if a
//! check fails.

use std::path::{Path, PathBuf};

use crate::credentials::CredentialStore;
use crate::notice::Notice;
use crate::proof_forum::{
    BotIdentity, DiscordServer, ProofForumCandidate, ProofForumError, SetupForum,
};
use crate::settings::{Settings, folders_overlap};

/// Why a check refused the settings. Each is a translation key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckFailure {
    /// No bot token was entered.
    TokenRequired,
    /// Discord rejected the bot token.
    TokenRejected,
    /// Discord could not be reached, or answered unexpectedly.
    DiscordUnavailable,
    /// The server or the Proof Forum was left empty.
    FieldsRequired,
    /// The bot is not on the chosen server.
    ServerNotFound,
    /// The Proof Forum is not a forum on the chosen server.
    ForumNotFound,
    /// The bot lacks a permission in the Proof Forum.
    PermissionsMissing,
    /// The Supplier Proof Forum is the Proof Forum, or the Supplier Folder
    /// overlaps the Proof Folder.
    SupplierNotDistinct,
    /// The Supplier Proof Forum is not a forum on the chosen server, or could
    /// not be checked.
    SupplierForumCheckFailed,
    /// The bot lacks a permission in the Supplier Proof Forum.
    SupplierPermissionsMissing,
    /// No Proof Folder was chosen.
    FolderRequired,
}

impl CheckFailure {
    /// Every key [`Self::key`] can return; both catalogs define them.
    pub const KEYS: [&'static str; 11] = [
        "setup-token-required",
        "setup-token-invalid",
        "setup-discord-error",
        "setup-fields-required",
        "settings-discord-server-missing",
        "settings-discord-forum-missing",
        "setup-permissions-missing",
        "supplier-settings-distinct",
        "supplier-forum-check-failed",
        "supplier-permissions-missing",
        "setup-folder-required",
    ];

    pub fn key(&self) -> &'static str {
        let index = match self {
            Self::TokenRequired => 0,
            Self::TokenRejected => 1,
            Self::DiscordUnavailable => 2,
            Self::FieldsRequired => 3,
            Self::ServerNotFound => 4,
            Self::ForumNotFound => 5,
            Self::PermissionsMissing => 6,
            Self::SupplierNotDistinct => 7,
            Self::SupplierForumCheckFailed => 8,
            Self::SupplierPermissionsMissing => 9,
            Self::FolderRequired => 10,
        };
        Self::KEYS[index]
    }

    fn from_discord(error: ProofForumError) -> Self {
        match error {
            ProofForumError::Unauthorized => Self::TokenRejected,
            _ => Self::DiscordUnavailable,
        }
    }
}

impl From<CheckFailure> for Notice {
    fn from(failure: CheckFailure) -> Self {
        Notice::new(failure.key())
    }
}

/// Checks a pasted bot token: it is not empty and Discord accepts it.
pub fn check_token(setup: &dyn SetupForum, token: &str) -> Result<BotIdentity, CheckFailure> {
    if token.trim().is_empty() {
        return Err(CheckFailure::TokenRequired);
    }
    setup.bot_identity().map_err(CheckFailure::from_discord)
}

/// Checks that the bot has every permission it needs in the Proof Forum.
pub fn check_proof_forum(
    setup: &dyn SetupForum,
    server_id: &str,
    forum_id: &str,
) -> Result<(), CheckFailure> {
    match setup.check_permissions(server_id, forum_id) {
        Ok(report) if report.sufficient() => Ok(()),
        Ok(_) | Err(ProofForumError::MissingPermission) => Err(CheckFailure::PermissionsMissing),
        Err(ProofForumError::NotFound) => Err(CheckFailure::ForumNotFound),
        Err(error) => Err(CheckFailure::from_discord(error)),
    }
}

/// Checks the Supplier Proof Forum the way the Proof Forum is checked, and
/// that it is a different forum.
pub fn check_supplier_forum(
    setup: &dyn SetupForum,
    server_id: &str,
    proof_forum_id: &str,
    supplier_forum_id: &str,
) -> Result<(), CheckFailure> {
    if supplier_forum_id.trim() == proof_forum_id.trim() {
        return Err(CheckFailure::SupplierNotDistinct);
    }
    match setup.check_permissions(server_id, supplier_forum_id.trim()) {
        Ok(report) if report.sufficient() => Ok(()),
        Ok(_) | Err(ProofForumError::MissingPermission) => {
            Err(CheckFailure::SupplierPermissionsMissing)
        }
        Err(ProofForumError::Unauthorized) => Err(CheckFailure::TokenRejected),
        Err(_) => Err(CheckFailure::SupplierForumCheckFailed),
    }
}

/// Checks the folders before they are saved: a Proof Folder is chosen, the
/// Supplier Folder lies apart from it, and the Photo Intake folders follow
/// their rules (`photo_organizer::validate_folders`).
pub fn check_folders(settings: &Settings) -> Result<(), Notice> {
    if settings.proof_folder.as_os_str().is_empty() {
        return Err(CheckFailure::FolderRequired.into());
    }
    if let Some(supplier) = settings.supplier_folder()
        && folders_overlap(supplier, &settings.proof_folder)
    {
        return Err(CheckFailure::SupplierNotDistinct.into());
    }
    crate::photo_organizer::validate_folders(settings)
}

/// The Discord section of Pengaturan, as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscordConnection {
    pub token: String,
    pub server_id: String,
    pub proof_forum_id: String,
    /// Empty for none.
    pub supplier_proof_forum_id: String,
}

impl DiscordConnection {
    /// The connection as saved: the settings and the token from the store.
    pub fn saved(settings: &Settings, token: &str) -> Self {
        Self {
            token: token.to_owned(),
            server_id: settings.server_id.clone(),
            proof_forum_id: settings.proof_forum_id.clone(),
            supplier_proof_forum_id: settings
                .supplier_proof_forum_id()
                .unwrap_or_default()
                .to_owned(),
        }
    }

    fn trimmed(&self) -> Self {
        Self {
            token: self.token.trim().to_owned(),
            server_id: self.server_id.trim().to_owned(),
            proof_forum_id: self.proof_forum_id.trim().to_owned(),
            supplier_proof_forum_id: self.supplier_proof_forum_id.trim().to_owned(),
        }
    }
}

/// Runs every check of first setup on a connection: the token, that the bot
/// is on the server and the forums are forums there, and the permissions in
/// the Proof Forum and, if one is set, the Supplier Proof Forum. Returns the
/// Proof Forum's category.
pub fn check_discord_connection(
    setup: &dyn SetupForum,
    connection: &DiscordConnection,
) -> Result<Option<String>, CheckFailure> {
    let connection = connection.trimmed();
    // What needs no Discord call first, so a slip is refused at once.
    if connection.token.is_empty() {
        return Err(CheckFailure::TokenRequired);
    }
    if connection.server_id.is_empty() || connection.proof_forum_id.is_empty() {
        return Err(CheckFailure::FieldsRequired);
    }
    if connection.supplier_proof_forum_id == connection.proof_forum_id {
        return Err(CheckFailure::SupplierNotDistinct);
    }
    check_token(setup, &connection.token)?;
    let servers = setup.list_servers().map_err(CheckFailure::from_discord)?;
    if !servers
        .iter()
        .any(|server| server.id == connection.server_id)
    {
        return Err(CheckFailure::ServerNotFound);
    }
    let forums = setup
        .list_proof_forums(&connection.server_id, None)
        .map_err(CheckFailure::from_discord)?;
    let Some(forum) = forums
        .iter()
        .find(|forum| forum.id == connection.proof_forum_id)
    else {
        return Err(CheckFailure::ForumNotFound);
    };
    check_proof_forum(setup, &connection.server_id, &connection.proof_forum_id)?;
    let supplier = &connection.supplier_proof_forum_id;
    if !supplier.is_empty() {
        if !forums.iter().any(|forum| &forum.id == supplier) {
            return Err(CheckFailure::SupplierForumCheckFailed);
        }
        check_supplier_forum(
            setup,
            &connection.server_id,
            &connection.proof_forum_id,
            supplier,
        )?;
    }
    Ok(forum.category_id.clone())
}

/// What the Discord section offers to choose from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscordChoices {
    pub servers: Vec<DiscordServer>,
    /// The forums on `server_id`, or on the first server if it isn't one.
    pub forums: Vec<ProofForumCandidate>,
    /// The server the forums are on, if the bot is on any.
    pub server_id: Option<String>,
}

/// The servers the bot is on, and the forums on `server_id` (or on the first
/// server when the bot is not on that one).
pub fn discord_choices(
    setup: &dyn SetupForum,
    server_id: &str,
) -> Result<DiscordChoices, CheckFailure> {
    let servers = setup.list_servers().map_err(CheckFailure::from_discord)?;
    let server = servers
        .iter()
        .find(|server| server.id == server_id.trim())
        .or_else(|| servers.first())
        .map(|server| server.id.clone());
    let forums = match &server {
        Some(server) => setup
            .list_proof_forums(server, None)
            .map_err(CheckFailure::from_discord)?,
        None => Vec::new(),
    };
    Ok(DiscordChoices {
        servers,
        forums,
        server_id: server,
    })
}

/// Why the Discord section's Simpan saved nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveFailure {
    /// A check refused the connection; nothing was written.
    Check(CheckFailure),
    /// The settings file couldn't be read or written, or the token couldn't
    /// be stored. A message key with its arguments.
    Storage(Notice),
}

impl SaveFailure {
    pub fn notice(&self) -> Notice {
        match self {
            Self::Check(failure) => failure.clone().into(),
            Self::Storage(notice) => notice.clone(),
        }
    }
}

/// The Discord section's Simpan: checks `connection` against Discord
/// through `setup` (built with the edited token), then stores the token in
/// `store` and the server and forums in the settings file at `path`. If a
/// check fails, nothing is written. The token is registered with the
/// activity log's redaction before anything else happens to it.
pub fn save_discord_connection(
    setup: &dyn SetupForum,
    store: &dyn CredentialStore,
    path: &Path,
    connection: &DiscordConnection,
) -> Result<Settings, SaveFailure> {
    let connection = connection.trimmed();
    if !connection.token.is_empty() {
        crate::activity_log::redact(&connection.token);
    }
    let mut settings =
        Settings::load(path).map_err(|error| SaveFailure::Storage(error.notice().clone()))?;
    let category_id = check_discord_connection(setup, &connection).map_err(SaveFailure::Check)?;
    settings.server_id = connection.server_id.clone();
    settings.category_id = category_id;
    settings.proof_forum_id = connection.proof_forum_id.clone();
    let supplier_folder = settings.supplier_folder().map(Path::to_path_buf);
    let supplier_forum = (!connection.supplier_proof_forum_id.is_empty())
        .then(|| connection.supplier_proof_forum_id.clone());
    settings.set_supplier(supplier_folder, supplier_forum);

    let previous_token = store.get().ok().flatten();
    store.set(&connection.token).map_err(|detail| {
        SaveFailure::Storage(Notice::new("settings-token-save-error").arg("detail", detail))
    })?;
    if let Err(detail) = settings.save(path) {
        // Put the old token back, so token and settings still belong together.
        if let Some(previous) = previous_token {
            let _ = store.set(&previous);
        }
        return Err(SaveFailure::Storage(
            Notice::new("settings-save-error").arg("detail", detail),
        ));
    }
    Ok(settings)
}

/// Saves the folders section: the Proof Folder and the Supplier Folder
/// (`None` clears it), after [`check_folders`]. Nothing is written if a check
/// fails.
pub fn save_folders(
    path: &Path,
    proof_folder: Option<PathBuf>,
    supplier_folder: Option<PathBuf>,
) -> Result<Settings, Notice> {
    let mut settings = Settings::load(path).map_err(|error| error.notice().clone())?;
    settings.proof_folder = proof_folder.unwrap_or_default();
    let forum = settings.supplier_proof_forum_id().map(str::to_owned);
    settings.set_supplier(supplier_folder, forum);
    check_folders(&settings)?;
    settings
        .save(path)
        .map_err(|detail| Notice::new("settings-save-error").arg("detail", detail))?;
    Ok(settings)
}

/// Saves the Photo Intake section after the folder checks. Nothing is
/// written if a check fails.
pub fn save_photo_intake(
    path: &Path,
    photo_intake: crate::settings::PhotoIntakeSettings,
) -> Result<Settings, Notice> {
    let mut settings = Settings::load(path).map_err(|error| error.notice().clone())?;
    settings.photo_intake = photo_intake;
    check_folders(&settings)?;
    settings
        .save(path)
        .map_err(|detail| Notice::new("settings-save-error").arg("detail", detail))?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemoryCredentialStore;
    use crate::proof_forum::fake::FakeProofForum;

    const SERVER: &str = "100";
    const FORUM: &str = "200";
    const SUPPLIER_FORUM: &str = "300";
    const OTHER_FORUM: &str = "400";

    /// A bot on one server with three forums, all permissions granted.
    fn discord() -> FakeProofForum {
        let forum = FakeProofForum::new();
        forum.add_server(SERVER, "Gudang");
        forum.add_category(SERVER, "150", "Arsip");
        forum.add_forum(SERVER, FORUM, "bukti-kirim", Some("150"));
        forum.add_forum(SERVER, SUPPLIER_FORUM, "bukti-pemasok", Some("150"));
        forum.add_forum(SERVER, OTHER_FORUM, "lain", None);
        forum
    }

    struct Saved {
        _dir: tempfile::TempDir,
        path: PathBuf,
        store: MemoryCredentialStore,
    }

    impl Saved {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(
                &path,
                r#"{"proof_folder":"/srv/bukti","server_id":"100","proof_forum_id":"400"}"#,
            )
            .unwrap();
            let store = MemoryCredentialStore::new();
            store.set("old-token").unwrap();
            Self {
                _dir: dir,
                path,
                store,
            }
        }

        fn file(&self) -> String {
            std::fs::read_to_string(&self.path).unwrap()
        }
    }

    /// Breaks one thing about Discord or the edited connection.
    type BreakIt = fn(&FakeProofForum, &mut DiscordConnection);

    fn connection() -> DiscordConnection {
        DiscordConnection {
            token: "new-token".into(),
            server_id: SERVER.into(),
            proof_forum_id: FORUM.into(),
            supplier_proof_forum_id: SUPPLIER_FORUM.into(),
        }
    }

    #[test]
    fn simpan_saves_the_checked_connection_and_the_token() {
        let saved = Saved::new();
        let settings =
            save_discord_connection(&discord(), &saved.store, &saved.path, &connection()).unwrap();
        assert_eq!(settings.proof_forum_id, FORUM);
        assert_eq!(settings.category_id.as_deref(), Some("150"));
        assert_eq!(settings.supplier_proof_forum_id(), Some(SUPPLIER_FORUM));
        assert_eq!(Settings::load(&saved.path).unwrap(), settings);
        assert_eq!(saved.store.get().unwrap().as_deref(), Some("new-token"));
    }

    #[test]
    fn a_failed_check_saves_neither_settings_nor_token() {
        let cases: [(&str, BreakIt, CheckFailure); 9] = [
            (
                "empty token",
                |_, c| c.token = "  ".into(),
                CheckFailure::TokenRequired,
            ),
            (
                "rejected token",
                |d, _| d.reject_token(),
                CheckFailure::TokenRejected,
            ),
            (
                "Discord down",
                |d, _| d.fail_next_call(ProofForumError::Unavailable("down".into())),
                CheckFailure::DiscordUnavailable,
            ),
            (
                "no forum",
                |_, c| c.proof_forum_id.clear(),
                CheckFailure::FieldsRequired,
            ),
            (
                "bot not on server",
                |_, c| c.server_id = "999".into(),
                CheckFailure::ServerNotFound,
            ),
            (
                "forum elsewhere",
                |_, c| c.proof_forum_id = "777".into(),
                CheckFailure::ForumNotFound,
            ),
            (
                "Proof Forum permission",
                |d, _| d.deny_permissions(FORUM, &["Attach Files"]),
                CheckFailure::PermissionsMissing,
            ),
            (
                "same forum twice",
                |_, c| c.supplier_proof_forum_id = FORUM.into(),
                CheckFailure::SupplierNotDistinct,
            ),
            (
                "Supplier Proof Forum permission",
                |d, _| d.deny_permissions(SUPPLIER_FORUM, &["Send Messages"]),
                CheckFailure::SupplierPermissionsMissing,
            ),
        ];
        for (case, break_it, expected) in cases {
            let saved = Saved::new();
            let before = saved.file();
            let discord = discord();
            let mut connection = connection();
            break_it(&discord, &mut connection);
            let result = save_discord_connection(&discord, &saved.store, &saved.path, &connection);
            assert_eq!(result, Err(SaveFailure::Check(expected)), "{case}");
            assert_eq!(saved.file(), before, "{case}: settings changed");
            assert_eq!(
                saved.store.get().unwrap().as_deref(),
                Some("old-token"),
                "{case}: token changed"
            );
        }
    }

    #[test]
    fn a_supplier_forum_not_on_the_server_is_refused() {
        let saved = Saved::new();
        let mut connection = connection();
        connection.supplier_proof_forum_id = "555".into();
        let result = save_discord_connection(&discord(), &saved.store, &saved.path, &connection);
        assert_eq!(
            result,
            Err(SaveFailure::Check(CheckFailure::SupplierForumCheckFailed))
        );
    }

    #[test]
    fn no_supplier_forum_clears_it_and_keeps_the_supplier_folder() {
        let saved = Saved::new();
        save_folders(
            &saved.path,
            Some("/srv/bukti".into()),
            Some("/srv/pemasok".into()),
        )
        .unwrap();
        save_discord_connection(&discord(), &saved.store, &saved.path, &connection()).unwrap();
        assert!(
            Settings::load(&saved.path)
                .unwrap()
                .supplier_archive()
                .is_some()
        );

        let mut connection = connection();
        connection.supplier_proof_forum_id.clear();
        let settings =
            save_discord_connection(&discord(), &saved.store, &saved.path, &connection).unwrap();
        assert_eq!(settings.supplier_proof_forum_id(), None);
        assert_eq!(settings.supplier_folder(), Some(Path::new("/srv/pemasok")));
    }

    #[test]
    fn folders_are_checked_before_they_are_saved() {
        let saved = Saved::new();
        let before = saved.file();
        for (proof, supplier, key) in [
            (None, None, "setup-folder-required"),
            (
                Some("/srv/bukti"),
                Some("/srv/bukti/pemasok"),
                "supplier-settings-distinct",
            ),
            (
                Some("/srv/bukti/pelanggan"),
                Some("/srv/bukti"),
                "supplier-settings-distinct",
            ),
        ] {
            let error = save_folders(
                &saved.path,
                proof.map(PathBuf::from),
                supplier.map(PathBuf::from),
            )
            .unwrap_err();
            assert_eq!(error.key, key);
            assert_eq!(saved.file(), before);
        }
        let settings = save_folders(
            &saved.path,
            Some("/srv/bukti-baru".into()),
            Some("/srv/pemasok".into()),
        )
        .unwrap();
        assert_eq!(settings.proof_folder, Path::new("/srv/bukti-baru"));
        assert_eq!(settings.supplier_archive(), None, "no forum yet");
    }

    #[test]
    fn photo_intake_folders_inside_the_proof_folder_are_refused() {
        let saved = Saved::new();
        let before = saved.file();
        let intake = crate::settings::PhotoIntakeSettings {
            intake_folder: Some("/srv/bukti/masuk".into()),
            ..Default::default()
        };
        assert!(save_photo_intake(&saved.path, intake).is_err());
        assert_eq!(saved.file(), before);
    }

    #[test]
    fn choices_list_the_servers_and_the_forums_of_the_chosen_server() {
        let discord = discord();
        discord.add_server("101", "Kantor");
        discord.add_forum("101", "201", "di-kantor", None);
        let choices = discord_choices(&discord, "101").unwrap();
        assert_eq!(choices.servers.len(), 2);
        assert_eq!(choices.server_id.as_deref(), Some("101"));
        assert_eq!(choices.forums.len(), 1);
        let first = discord_choices(&discord, "").unwrap();
        assert_eq!(first.server_id.as_deref(), Some(SERVER));
        assert_eq!(first.forums.len(), 3);
    }

    #[test]
    fn every_key_is_in_both_catalogs() {
        let keys = CheckFailure::KEYS
            .iter()
            .chain(&["settings-token-save-error", "settings-save-error"]);
        for catalog in ["id.ftl", "en.ftl"] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("locales")
                .join(catalog);
            let text = std::fs::read_to_string(path).unwrap();
            for key in keys.clone() {
                assert!(
                    text.lines()
                        .any(|line| line.starts_with(&format!("{key} ="))),
                    "{key} missing from {catalog}"
                );
            }
        }
    }
}
