//! In-memory Proof Forum for tests. It behaves like Discord as far as the
//! port contract goes (the same contract tests run against both), and lets a
//! test look at everything that landed or make the next call fail. It also
//! plays the setup side ([`SetupForum`]): the servers, categories and forums
//! a bot can see, whether Discord accepts its token, and which permissions it
//! lacks in a forum.

use std::sync::{Mutex, MutexGuard};

use std::collections::HashMap;

use super::{
    AttachmentId, BotIdentity, CustomerPost, CustomerPostId, DiscordCategory, DiscordServer,
    FetchedAttachment, FetchedMessage, MessageId, PermissionReport, PhotoAttachment, PostedMessage,
    ProofForum, ProofForumCandidate, ProofForumError, SetupForum, UploadLimits, discord_post_url,
};

/// The made-up application (and bot user) id of the fake's bot.
pub const BOT_ID: &str = "800000000000000000";

/// The made-up Discord server the fake's Proof Forum is on, for its
/// Customer Post links.
pub const SERVER_ID: &str = "900000000000000000";

/// A Customer Post and everything posted in it, first message included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeCustomerPost {
    pub id: CustomerPostId,
    pub title: String,
    pub archived: bool,
    pub messages: Vec<FakeMessage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeMessage {
    pub id: MessageId,
    pub label: String,
    pub attachments: Vec<FakeAttachment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeAttachment {
    pub id: AttachmentId,
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct State {
    next_id: u64,
    posts: Vec<FakeCustomerPost>,
    /// Posts in the separate Supplier Proof Forum.
    supplier_posts: Vec<FakeCustomerPost>,
    fail_next_post_message: Option<ProofForumError>,
    /// Calls to let through, then the error the next call fails with.
    fail_after: Option<(usize, ProofForumError)>,
    limits: UploadLimits,
    /// Attachment addresses carry this; bumping it expires the older ones.
    url_generation: u64,
    setup: SetupState,
}

/// What the bot can see and do, for the [`SetupForum`] side.
#[derive(Default)]
struct SetupState {
    token_rejected: bool,
    servers: Vec<DiscordServer>,
    categories: Vec<(String, DiscordCategory)>,
    forums: Vec<(String, ProofForumCandidate)>,
    missing_permissions: HashMap<String, Vec<String>>,
}

impl State {
    fn new_id(&mut self) -> String {
        self.next_id += 1;
        // Snowflake-like: increasing, so later things sort after earlier ones.
        format!("{}", 1_000_000_000_000 + self.next_id)
    }

    fn take_failure(&mut self) -> Result<(), ProofForumError> {
        match self.fail_after.take() {
            Some((0, error)) => Err(error),
            Some((calls, error)) => {
                self.fail_after = Some((calls - 1, error));
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn post_mut(&mut self, id: &CustomerPostId) -> Result<&mut FakeCustomerPost, ProofForumError> {
        self.posts
            .iter_mut()
            .chain(self.supplier_posts.iter_mut())
            .find(|p| &p.id == id)
            .ok_or(ProofForumError::NotFound)
    }
}

#[derive(Default)]
pub struct FakeProofForum {
    state: Mutex<State>,
}

impl FakeProofForum {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Everything in the Proof Forum, in creation order.
    pub fn customer_posts(&self) -> Vec<FakeCustomerPost> {
        self.state().posts.clone()
    }

    /// The Customer Posts titled exactly `title`.
    pub fn customer_posts_titled(&self, title: &str) -> Vec<FakeCustomerPost> {
        self.customer_posts()
            .into_iter()
            .filter(|p| p.title == title)
            .collect()
    }

    /// Everything in the Supplier Proof Forum, in creation order.
    pub fn supplier_posts(&self) -> Vec<FakeCustomerPost> {
        self.state().supplier_posts.clone()
    }

    /// The Supplier Posts titled exactly `title`.
    pub fn supplier_posts_titled(&self, title: &str) -> Vec<FakeCustomerPost> {
        self.supplier_posts()
            .into_iter()
            .filter(|p| p.title == title)
            .collect()
    }

    /// Archives a Customer Post, as Discord does after a period of inactivity.
    pub fn archive(&self, post: &CustomerPostId) {
        if let Ok(post) = self.state().post_mut(post) {
            post.archived = true;
        }
    }

    /// Deletes a message, as a Discord moderator could.
    pub fn delete_message(&self, post: &CustomerPostId, message: &MessageId) {
        if let Ok(post) = self.state().post_mut(post) {
            post.messages.retain(|m| &m.id != message);
        }
    }

    /// Changes what one message may carry; `post_message` enforces it.
    pub fn set_upload_limits(&self, limits: UploadLimits) {
        self.state().limits = limits;
    }

    /// Removes every attachment of a message, as editing it in Discord could.
    pub fn remove_attachments(&self, post: &CustomerPostId, message: &MessageId) {
        if let Ok(post) = self.state().post_mut(post)
            && let Some(message) = post.messages.iter_mut().find(|m| &m.id == message)
        {
            message.attachments.clear();
        }
    }

    /// Expires every attachment address handed out so far, as Discord does
    /// after a while; fetching the message again gives a fresh one.
    pub fn expire_attachment_urls(&self) {
        self.state().url_generation += 1;
    }

    /// Deletes one attachment from a message, as a moderator could.
    pub fn delete_attachment(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
        attachment: &AttachmentId,
    ) {
        if let Ok(post) = self.state().post_mut(post)
            && let Some(message) = post.messages.iter_mut().find(|m| &m.id == message)
        {
            message.attachments.retain(|a| &a.id != attachment);
        }
    }

    /// Makes the next `post_message` call fail with `error`, posting nothing.
    pub fn fail_next_post_message(&self, error: ProofForumError) {
        self.state().fail_next_post_message = Some(error);
    }

    /// Makes the next call of any kind fail with `error`.
    pub fn fail_next_call(&self, error: ProofForumError) {
        self.fail_after(0, error);
    }

    /// Lets the next `calls` calls of any kind through, then makes the one
    /// after fail with `error`: Discord dropping out in the middle of a pass.
    pub fn fail_after(&self, calls: usize, error: ProofForumError) {
        self.state().fail_after = Some((calls, error));
    }

    /// Makes Discord reject the bot token from now on (HTTP 401).
    pub fn reject_token(&self) {
        self.state().setup.token_rejected = true;
    }

    /// A server the bot has been invited to.
    pub fn add_server(&self, id: &str, name: &str) {
        self.state().setup.servers.push(DiscordServer {
            id: id.to_owned(),
            name: name.to_owned(),
        });
    }

    /// A channel category on `server`.
    pub fn add_category(&self, server: &str, id: &str, name: &str) {
        self.state().setup.categories.push((
            server.to_owned(),
            DiscordCategory {
                id: id.to_owned(),
                name: name.to_owned(),
            },
        ));
    }

    /// A forum channel on `server`, in `category` if given.
    pub fn add_forum(&self, server: &str, id: &str, name: &str, category: Option<&str>) {
        self.state().setup.forums.push((
            server.to_owned(),
            ProofForumCandidate {
                id: id.to_owned(),
                name: name.to_owned(),
                category_id: category.map(str::to_owned),
            },
        ));
    }

    /// Takes `permissions` away from the bot in the forum `forum`.
    pub fn deny_permissions(&self, forum: &str, permissions: &[&str]) {
        self.state().setup.missing_permissions.insert(
            forum.to_owned(),
            permissions.iter().map(|p| (*p).to_owned()).collect(),
        );
    }
}

impl SetupForum for FakeProofForum {
    fn bot_identity(&self) -> Result<BotIdentity, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.setup.check_token()?;
        Ok(BotIdentity {
            application_id: BOT_ID.to_owned(),
            user_id: BOT_ID.to_owned(),
            public: true,
        })
    }

    fn list_servers(&self) -> Result<Vec<DiscordServer>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.setup.check_token()?;
        Ok(state.setup.servers.clone())
    }

    fn list_categories(&self, server_id: &str) -> Result<Vec<DiscordCategory>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.setup.check_server(server_id)?;
        Ok(state
            .setup
            .categories
            .iter()
            .filter(|(server, _)| server == server_id)
            .map(|(_, category)| category.clone())
            .collect())
    }

    fn list_proof_forums(
        &self,
        server_id: &str,
        category_id: Option<&str>,
    ) -> Result<Vec<ProofForumCandidate>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.setup.check_server(server_id)?;
        Ok(state
            .setup
            .forums
            .iter()
            .filter(|(server, forum)| {
                server == server_id
                    && category_id.is_none_or(|id| forum.category_id.as_deref() == Some(id))
            })
            .map(|(_, forum)| forum.clone())
            .collect())
    }

    fn check_permissions(
        &self,
        server_id: &str,
        forum_id: &str,
    ) -> Result<PermissionReport, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.setup.check_server(server_id)?;
        // Like Discord, the channel is looked up by id alone.
        if !state
            .setup
            .forums
            .iter()
            .any(|(_, forum)| forum.id == forum_id)
        {
            return Err(ProofForumError::NotFound);
        }
        Ok(PermissionReport {
            missing: state
                .setup
                .missing_permissions
                .get(forum_id)
                .cloned()
                .unwrap_or_default(),
        })
    }
}

impl SetupState {
    fn check_token(&self) -> Result<(), ProofForumError> {
        if self.token_rejected {
            Err(ProofForumError::Unauthorized)
        } else {
            Ok(())
        }
    }

    fn check_server(&self, server_id: &str) -> Result<(), ProofForumError> {
        self.check_token()?;
        if self.servers.iter().any(|server| server.id == server_id) {
            Ok(())
        } else {
            Err(ProofForumError::NotFound)
        }
    }
}

/// The made-up address of an attachment, valid until the next
/// [`FakeProofForum::expire_attachment_urls`].
fn attachment_url(attachment: &FakeAttachment, generation: u64) -> String {
    format!(
        "https://cdn.fake.invalid/attachments/{}/{}?v={generation}",
        attachment.id.0, attachment.file_name
    )
}

fn fetched(message: &FakeMessage, generation: u64) -> FetchedMessage {
    FetchedMessage {
        id: message.id.clone(),
        label: message.label.clone(),
        attachments: message
            .attachments
            .iter()
            .map(|a| FetchedAttachment {
                id: a.id.clone(),
                file_name: a.file_name.clone(),
                size: a.bytes.len() as u64,
                url: attachment_url(a, generation),
            })
            .collect(),
    }
}

impl ProofForum for FakeProofForum {
    fn list_customer_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        Ok(state
            .posts
            .iter()
            .map(|p| CustomerPost {
                id: p.id.clone(),
                title: p.title.clone(),
                archived: p.archived,
            })
            .collect())
    }

    fn create_customer_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        self.create_post(false, title, first_message)
    }

    fn list_supplier_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        Ok(state
            .supplier_posts
            .iter()
            .map(|p| CustomerPost {
                id: p.id.clone(),
                title: p.title.clone(),
                archived: p.archived,
            })
            .collect())
    }

    fn create_supplier_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        self.create_post(true, title, first_message)
    }

    fn rename_customer_post(
        &self,
        post: &CustomerPostId,
        title: &str,
    ) -> Result<(), ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        state.post_mut(post)?.title = title.to_owned();
        Ok(())
    }

    fn post_message(
        &self,
        post: &CustomerPostId,
        label: &str,
        photos: &[PhotoAttachment],
    ) -> Result<PostedMessage, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        if let Some(error) = state.fail_next_post_message.take() {
            return Err(error);
        }
        let limits = state.limits;
        if photos.len() > limits.max_attachments {
            return Err(ProofForumError::Unexpected(format!(
                "{} attachments, Discord allows {}",
                photos.len(),
                limits.max_attachments
            )));
        }
        let total: u64 = photos.iter().map(|p| p.bytes.len() as u64).sum();
        if total > limits.max_bytes {
            return Err(ProofForumError::Unexpected(format!(
                "{total} bytes of attachments, Discord allows {}",
                limits.max_bytes
            )));
        }
        state.post_mut(post)?;
        let message_id = MessageId(state.new_id());
        let attachments: Vec<_> = photos
            .iter()
            .map(|photo| FakeAttachment {
                id: AttachmentId(state.new_id()),
                file_name: photo.file_name.clone(),
                bytes: photo.bytes.clone(),
            })
            .collect();
        let attachment_ids = attachments.iter().map(|a| a.id.clone()).collect();
        let post = state.post_mut(post)?;
        // Like Discord: a new message brings an archived post back.
        post.archived = false;
        post.messages.push(FakeMessage {
            id: message_id.clone(),
            label: label.to_owned(),
            attachments,
        });
        Ok(PostedMessage {
            message_id,
            attachment_ids,
        })
    }

    fn fetch_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
    ) -> Result<Option<FetchedMessage>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        let generation = state.url_generation;
        let post = state.post_mut(post)?;
        Ok(post
            .messages
            .iter()
            .find(|m| &m.id == message)
            .map(|m| fetched(m, generation)))
    }

    fn edit_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
        label: &str,
    ) -> Result<Option<FetchedMessage>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        let generation = state.url_generation;
        let post = state.post_mut(post)?;
        let Some(found) = post.messages.iter_mut().find(|m| &m.id == message) else {
            return Ok(None);
        };
        found.label = label.to_owned();
        let edited = fetched(found, generation);
        // Like the Discord adapter, which reopens an archived post to edit in it.
        post.archived = false;
        Ok(Some(edited))
    }

    fn upload_limits(&self) -> UploadLimits {
        self.state().limits
    }

    fn download_attachment(&self, url: &str) -> Result<Option<Vec<u8>>, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        let generation = state.url_generation;
        Ok(state
            .posts
            .iter()
            .flat_map(|p| &p.messages)
            .flat_map(|m| &m.attachments)
            .find(|a| attachment_url(a, generation) == url)
            .map(|a| a.bytes.clone()))
    }

    fn customer_post_url(&self, post: &CustomerPostId) -> String {
        discord_post_url(SERVER_ID, post)
    }

    fn supplier_post_url(&self, post: &CustomerPostId) -> String {
        discord_post_url(SERVER_ID, post)
    }
}

impl FakeProofForum {
    fn create_post(
        &self,
        supplier: bool,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        let mut state = self.state();
        state.take_failure()?;
        // In a forum, the post and its first message share one id.
        let id = state.new_id();
        let post = FakeCustomerPost {
            id: CustomerPostId(id.clone()),
            title: title.to_owned(),
            archived: false,
            messages: vec![FakeMessage {
                id: MessageId(id.clone()),
                label: first_message.to_owned(),
                attachments: Vec::new(),
            }],
        };
        if supplier {
            state.supplier_posts.push(post);
        } else {
            state.posts.push(post);
        }
        Ok(CustomerPost {
            id: CustomerPostId(id),
            title: title.to_owned(),
            archived: false,
        })
    }
}
