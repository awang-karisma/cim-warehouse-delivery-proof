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

    /// The web address that opens the Customer Post in Discord. Built from
    /// ids alone, with no Discord call.
    fn customer_post_url(&self, post: &CustomerPostId) -> String;
}

/// `https://discord.com/channels/<server>/<post>`: opens a Customer Post in
/// the browser or the Discord app.
pub fn discord_post_url(server_id: &str, post: &CustomerPostId) -> String {
    format!("https://discord.com/channels/{server_id}/{}", post.0)
}
