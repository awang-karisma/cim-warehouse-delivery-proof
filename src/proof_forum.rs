//! The Proof Forum port: every Discord operation the app needs, behind one
//! trait (ADR 0001). The production adapter is [`discord::DiscordProofForum`]
//! (REST, bot token, no gateway); [`fake::FakeProofForum`] is the in-memory
//! fake the engine tests run against. A later central server would be a third
//! implementation.

pub mod discord;
pub mod fake;

use std::fmt;

/// Discord snowflake of a Customer Post (a forum thread).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomerPostId(pub String);

/// Discord snowflake of a message in a Customer Post.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageId(pub String);

/// Discord snowflake of one attachment (one uploaded Proof Photo) of a message.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttachmentId(pub String);

/// A Customer Post as listed in the Proof Forum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomerPost {
    pub id: CustomerPostId,
    pub title: String,
    pub archived: bool,
}

/// One Proof Photo to attach to a message, as it should appear in Discord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhotoAttachment {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

/// What one message may carry: the most attachments and the most attachment
/// bytes in total. Discord's total depends on the server's boost level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadLimits {
    pub max_attachments: usize,
    pub max_bytes: u64,
}

impl UploadLimits {
    /// Bytes left for the request's own JSON and framing.
    const REQUEST_HEADROOM: u64 = 64 * 1024;

    /// Limits for a server that allows `upload_bytes` per upload.
    pub fn for_total(upload_bytes: u64) -> Self {
        Self {
            max_attachments: 10,
            max_bytes: upload_bytes.saturating_sub(Self::REQUEST_HEADROOM),
        }
    }
}

impl Default for UploadLimits {
    /// What every Discord server allows: 10 attachments, 10 MiB less room
    /// for the rest of the request.
    fn default() -> Self {
        Self::for_total(10 * 1024 * 1024)
    }
}

/// What Discord confirmed for a posted message: its id, and one attachment
/// id per photo, in the order the photos were given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostedMessage {
    pub message_id: MessageId,
    pub attachment_ids: Vec<AttachmentId>,
}

/// A message as it currently exists in a Customer Post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedMessage {
    pub id: MessageId,
    pub label: String,
    pub attachments: Vec<FetchedAttachment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedAttachment {
    pub id: AttachmentId,
    pub file_name: String,
    pub size: u64,
    /// Where Discord serves the photo. The address is signed and expires, so
    /// fetch the message again for a fresh one rather than storing it.
    pub url: String,
}

/// Why a Proof Forum operation failed. Auth, permission and missing-forum
/// failures stop an upload pass; the others may succeed on a later pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofForumError {
    /// The bot token was rejected (HTTP 401).
    Unauthorized,
    /// The bot lacks a permission in the Proof Forum (HTTP 403).
    MissingPermission,
    /// The Proof Forum, or a Customer Post in it, no longer exists (HTTP 404).
    NotFound,
    /// Discord is unreachable, rate-limited for too long, or failing (5xx).
    Unavailable(String),
    /// Discord answered with something the adapter did not expect.
    Unexpected(String),
}

impl fmt::Display for ProofForumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("Discord rejected the bot token"),
            Self::MissingPermission => f.write_str("the bot lacks a permission in the Proof Forum"),
            Self::NotFound => f.write_str("the Proof Forum or Customer Post was not found"),
            Self::Unavailable(detail) => write!(f, "Discord is unavailable: {detail}"),
            Self::Unexpected(detail) => write!(f, "unexpected Discord response: {detail}"),
        }
    }
}

impl std::error::Error for ProofForumError {}

/// The Discord seam. Implementations are blocking; the window runs the
/// engine on a background thread.
pub trait ProofForum: Send + Sync {
    /// Every Customer Post in the Proof Forum, active and archived.
    fn list_customer_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError>;

    /// Creates a Customer Post titled `title`, whose first message is
    /// `first_message` (Discord forum posts can't be empty).
    fn create_customer_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError>;

    /// Explicitly changes the title of an existing Customer Post.
    fn rename_customer_post(
        &self,
        post: &CustomerPostId,
        title: &str,
    ) -> Result<(), ProofForumError>;

    /// Posts one message labelled `label` with `photos` attached into the
    /// Customer Post, archived or not.
    fn post_message(
        &self,
        post: &CustomerPostId,
        label: &str,
        photos: &[PhotoAttachment],
    ) -> Result<PostedMessage, ProofForumError>;

    /// The message as it exists now, or `None` if it was deleted.
    fn fetch_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
    ) -> Result<Option<FetchedMessage>, ProofForumError>;

    /// What one message may carry, read from Discord where possible. Falls
    /// back to the limits every server has when Discord can't say.
    fn upload_limits(&self) -> UploadLimits {
        UploadLimits::default()
    }

    /// The bytes behind a [`FetchedAttachment::url`], for showing the photo in
    /// the app. `None` if Discord no longer serves it (expired address or
    /// deleted attachment). Never saved as a file (ADR 0002).
    fn download_attachment(&self, _url: &str) -> Result<Option<Vec<u8>>, ProofForumError> {
        Err(ProofForumError::Unexpected(
            "this Proof Forum cannot download attachments".to_owned(),
        ))
    }

    /// Replaces the label of a message the app posted, keeping its photos,
    /// in an archived Customer Post too. The message as edited, or `None` if
    /// it was deleted. The app edits labels only for Responsible Staff and
    /// Courier changes, and never deletes (ADR 0002).
    fn edit_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
        label: &str,
    ) -> Result<Option<FetchedMessage>, ProofForumError>;

    /// The web address that opens the Customer Post in Discord. Built from
    /// ids alone, with no Discord call.
    fn customer_post_url(&self, post: &CustomerPostId) -> String;

    /// Every Supplier Post in the configured Supplier Proof Forum.
    /// Implementations that do not support suppliers retain the Customer
    /// behavior, which keeps existing fake/central ports source-compatible.
    fn list_supplier_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        self.list_customer_posts()
    }

    /// Creates a Supplier Post titled exactly `title`.
    fn create_supplier_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        self.create_customer_post(title, first_message)
    }

    /// Explicitly changes the title of an existing Supplier Post. Posts are
    /// threads, addressed by id whichever forum holds them, so this renames
    /// it like a Customer Post.
    fn rename_supplier_post(
        &self,
        post: &CustomerPostId,
        title: &str,
    ) -> Result<(), ProofForumError> {
        self.rename_customer_post(post, title)
    }

    /// URL of a Supplier Post in the configured Supplier Proof Forum.
    fn supplier_post_url(&self, post: &CustomerPostId) -> String {
        self.customer_post_url(post)
    }
}

/// Information needed to build the Discord bot invite link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotIdentity {
    pub application_id: String,
    pub user_id: String,
    pub public: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscordServer {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscordCategory {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofForumCandidate {
    pub id: String,
    pub name: String,
    pub category_id: Option<String>,
}

/// The permissions needed for uploads and setup.
/// View Channel, Send Messages, Send Messages in Threads, Create Public Threads,
/// Attach Files and Read Message History.
pub const PRODUCTION_BOT_PERMISSIONS: u64 = 309_237_746_688;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionReport {
    pub missing: Vec<String>,
}

impl PermissionReport {
    pub fn sufficient(&self) -> bool {
        self.missing.is_empty()
    }
}

/// Setup operations used by the first-run wizard. Kept separate from upload
/// operations so a central server can implement setup without pretending to
/// be a Proof Forum.
pub trait SetupForum: Send + Sync {
    fn bot_identity(&self) -> Result<BotIdentity, ProofForumError>;
    fn list_servers(&self) -> Result<Vec<DiscordServer>, ProofForumError>;
    fn list_categories(&self, server_id: &str) -> Result<Vec<DiscordCategory>, ProofForumError>;
    fn list_proof_forums(
        &self,
        server_id: &str,
        category_id: Option<&str>,
    ) -> Result<Vec<ProofForumCandidate>, ProofForumError>;
    fn check_permissions(
        &self,
        server_id: &str,
        forum_id: &str,
    ) -> Result<PermissionReport, ProofForumError>;
}

/// Builds the OAuth URL shown by the setup wizard.
pub fn bot_invite_url(application_id: &str) -> String {
    format!(
        "https://discord.com/oauth2/authorize?client_id={application_id}&scope=bot&permissions={PRODUCTION_BOT_PERMISSIONS}"
    )
}

/// `https://discord.com/channels/<server>/<post>`: opens a Customer Post in
/// the browser or the Discord app.
pub fn discord_post_url(server_id: &str, post: &CustomerPostId) -> String {
    format!("https://discord.com/channels/{server_id}/{}", post.0)
}
