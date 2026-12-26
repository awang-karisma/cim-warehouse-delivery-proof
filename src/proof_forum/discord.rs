//! The production Proof Forum: Discord's REST API with a bot token, no
//! gateway connection. Blocking; run it off the UI thread.
//!
//! Every request goes through [`DiscordProofForum::send`], which owns the
//! resilience rules, so every endpoint gets them:
//! - **Rate limits:** a 429 is waited out (Discord's `retry_after`) and
//!   retried; an exhausted bucket (`X-RateLimit-Remaining: 0`) is waited out
//!   before the next request. A wait longer than a minute is reported as
//!   unavailable instead of slept through.
//! - **Transient failures** (network errors, 5xx) are retried with doubling
//!   backoff, then reported as unavailable; the next pass tries again.
//! - **Stop errors:** 401, 403 and 404 map to [`ProofForumError::Unauthorized`],
//!   [`ProofForumError::MissingPermission`] and [`ProofForumError::NotFound`],
//!   never retried.
//!
//! HTTP goes through a [`Transport`] and waits through a sleep function, both
//! replaceable so tests replay recorded responses without network or delays.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use ureq::http::{Method, Request};

use super::{
    AttachmentId, BotIdentity, CustomerPost, CustomerPostId, DiscordCategory, DiscordServer,
    FetchedAttachment, FetchedMessage, MessageId, PermissionReport, PhotoAttachment, PostedMessage,
    ProofForum, ProofForumCandidate, ProofForumError, SetupForum, UploadLimits, discord_post_url,
};

const API_BASE: &str = "https://discord.com/api/v10";
/// Discord's JSON error code for a message that no longer exists.
const UNKNOWN_MESSAGE: i64 = 10008;
/// Hosts Discord serves attachments from.
const ATTACHMENT_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];
/// Discord's JSON error code for an edit in an archived thread.
const THREAD_ARCHIVED: i64 = 50083;
const MAX_RATE_LIMIT_RETRIES: u32 = 5;
/// A longer wait than this is reported as unavailable rather than slept through.
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// Attempts at one request when it fails transiently (network error, 5xx).
const MAX_TRANSIENT_ATTEMPTS: u32 = 5;
/// The wait before the first retry after a transient failure; doubles each time.
const FIRST_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const MAX_RESPONSE_BYTES: u64 = 16 * 1024 * 1024;

/// One HTTP request to Discord. Its `Debug` hides the `Authorization` header.
#[derive(Clone)]
pub struct HttpRequest {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl std::fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let headers: Vec<_> = self
            .headers
            .iter()
            .map(|(name, value)| {
                let value = if name.eq_ignore_ascii_case("authorization") {
                    "[redacted]"
                } else {
                    value.as_str()
                };
                (name, value)
            })
            .collect();
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("headers", &headers)
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Discord's answer: status, headers and the whole body.
#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// The first header called `name`, ignoring case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn header_secs(&self, name: &str) -> Option<f64> {
        self.header(name)?.trim().parse().ok()
    }
}

/// Sends one request and returns Discord's answer, whatever its status. An
/// `Err` means no answer arrived (network error, timeout); its text must not
/// contain the request's headers.
pub trait Transport: Send + Sync {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String>;
}

/// Waits out a rate limit or a backoff. [`thread::sleep`] in production.
pub type Sleep = Arc<dyn Fn(Duration) + Send + Sync>;

/// The production transport: HTTPS with `ureq`.
struct UreqTransport {
    agent: ureq::Agent,
}

impl UreqTransport {
    fn new() -> Self {
        let user_agent = format!(
            "DiscordBot (warehouse-delivery-proof, {})",
            env!("CARGO_PKG_VERSION")
        );
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(user_agent)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .into();
        Self { agent }
    }
}

impl Transport for UreqTransport {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let mut builder = Request::builder().method(request.method).uri(request.url);
        for (name, value) in &request.headers {
            builder = builder.header(*name, value);
        }
        let request = builder.body(request.body).map_err(|e| e.to_string())?;
        let mut response = self.agent.run(request).map_err(|e| e.to_string())?;
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_RESPONSE_BYTES)
            .read_to_vec()
            .map_err(|e| e.to_string())?;
        Ok(HttpResponse {
            status: response.status().as_u16(),
            headers,
            body,
        })
    }
}

/// Where the bot posts: its token, the server and the Proof Forum channel.
pub struct DiscordProofForum {
    transport: Arc<dyn Transport>,
    sleep: Sleep,
    token: String,
    server_id: String,
    proof_forum_id: String,
    supplier_proof_forum_id: Option<String>,
    /// An exhausted rate-limit bucket: no request before this instant.
    resume_at: Mutex<Option<Instant>>,
    /// What one message may carry, asked of Discord once.
    limits: Mutex<Option<UploadLimits>>,
}

// Hand-written so the bot token never reaches a log or a test failure.
impl std::fmt::Debug for DiscordProofForum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordProofForum")
            .field("server_id", &self.server_id)
            .field("proof_forum_id", &self.proof_forum_id)
            .finish_non_exhaustive()
    }
}

/// What Discord answered a request: its JSON, or an error code the caller
/// asked to handle itself.
enum Answer {
    Json(Value),
    Refused(i64),
}

enum Body {
    Empty,
    Json(Value),
    Multipart { boundary: String, bytes: Vec<u8> },
}

impl Body {
    /// The `Content-Type` header and the bytes to send.
    fn encode(self) -> (Option<String>, Vec<u8>) {
        match self {
            Body::Empty => (None, Vec::new()),
            Body::Json(value) => (
                Some("application/json".to_owned()),
                value.to_string().into_bytes(),
            ),
            Body::Multipart { boundary, bytes } => (
                Some(format!("multipart/form-data; boundary={boundary}")),
                bytes,
            ),
        }
    }
}

impl DiscordProofForum {
    pub fn new(token: &str, server_id: &str, proof_forum_id: &str) -> Self {
        Self {
            transport: Arc::new(UreqTransport::new()),
            sleep: Arc::new(thread::sleep),
            token: token.trim().to_owned(),
            server_id: server_id.trim().to_owned(),
            proof_forum_id: proof_forum_id.trim().to_owned(),
            supplier_proof_forum_id: None,
            resume_at: Mutex::new(None),
            limits: Mutex::new(None),
        }
    }

    /// Sends requests through `transport` instead of HTTPS (tests replay
    /// recorded responses this way).
    pub fn with_transport(mut self, transport: Arc<dyn Transport>) -> Self {
        self.transport = transport;
        self
    }

    /// Waits for rate limits and backoff with `sleep` instead of sleeping.
    pub fn with_sleep(mut self, sleep: Sleep) -> Self {
        self.sleep = sleep;
        self
    }

    /// Configures a second forum on the same Discord server for Supplier
    /// receipts. Customer requests continue using the original forum.
    pub fn with_supplier_forum(mut self, forum_id: &str) -> Self {
        self.supplier_proof_forum_id = Some(forum_id.trim().to_owned());
        self
    }

    /// Sends one API request with the rate-limit, retry and error-mapping
    /// rules (see the module docs). `Ok(Value::Null)` for an unknown message.
    fn send(&self, method: Method, path: &str, body: Body) -> Result<Value, ProofForumError> {
        match self.send_or_refusal(method, path, body, &[])? {
            Answer::Json(json) => Ok(json),
            Answer::Refused(code) => Err(ProofForumError::Unexpected(format!(
                "Discord error code {code}"
            ))),
        }
    }

    /// [`Self::send`], except that an HTTP 400 carrying one of the Discord
    /// error codes in `expected` is answered as [`Answer::Refused`].
    fn send_or_refusal(
        &self,
        method: Method,
        path: &str,
        body: Body,
        expected: &[i64],
    ) -> Result<Answer, ProofForumError> {
        let (content_type, body) = body.encode();
        let mut headers = vec![("Authorization", format!("Bot {}", self.token))];
        if let Some(content_type) = content_type {
            headers.push(("Content-Type", content_type));
        }
        let request = HttpRequest {
            method: method.clone(),
            url: format!("{API_BASE}{path}"),
            headers,
            body,
        };
        let (mut rate_limited, mut failed) = (0, 0);
        loop {
            self.wait_for_bucket();
            let response = match self.transport.send(request.clone()) {
                Ok(response) => response,
                Err(error) => {
                    failed += 1;
                    let detail = format!("network error on {method} {path}: {error}");
                    self.back_off(failed, None, detail)?;
                    continue;
                }
            };
            let json: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
            let status = response.status;
            if status == 429 {
                rate_limited += 1;
                let wait = retry_after(&response, &json);
                if rate_limited > MAX_RATE_LIMIT_RETRIES || wait > MAX_RATE_LIMIT_WAIT {
                    log::warn!(
                        "Discord rate limit on {method} {path}: {:.1}s, giving up for this pass",
                        wait.as_secs_f64()
                    );
                    return Err(ProofForumError::Unavailable(format!(
                        "rate limited for {}s",
                        wait.as_secs_f64().ceil()
                    )));
                }
                log::info!(
                    "Discord rate limit on {method} {path}: waiting {:.2}s",
                    wait.as_secs_f64()
                );
                (self.sleep)(wait);
                continue;
            }
            self.remember_bucket(&response);
            if (500..=599).contains(&status) {
                failed += 1;
                let detail = format!("HTTP {status} on {method} {path}");
                self.back_off(failed, Some(&response), detail)?;
                continue;
            }
            let message = json["message"].as_str().unwrap_or("");
            let code = json["code"].as_i64();
            return match status {
                200..=299 => Ok(Answer::Json(json)),
                404 if code == Some(UNKNOWN_MESSAGE) => Ok(Answer::Json(Value::Null)),
                400 if let Some(code) = code.filter(|c| expected.contains(c)) => {
                    Ok(Answer::Refused(code))
                }
                401 | 403 | 404 => {
                    log::error!("Discord answered HTTP {status} on {method} {path}: {message}");
                    Err(match status {
                        401 => ProofForumError::Unauthorized,
                        403 => ProofForumError::MissingPermission,
                        _ => ProofForumError::NotFound,
                    })
                }
                _ => {
                    log::error!("Discord answered HTTP {status} on {method} {path}: {message}");
                    Err(ProofForumError::Unexpected(format!(
                        "HTTP {status} on {method} {path}: {message}"
                    )))
                }
            };
        }
    }

    /// After transient failure number `failed`: waits before the next attempt,
    /// or gives up as unavailable once the attempts are used up.
    fn back_off(
        &self,
        failed: u32,
        response: Option<&HttpResponse>,
        detail: String,
    ) -> Result<(), ProofForumError> {
        if failed >= MAX_TRANSIENT_ATTEMPTS {
            log::warn!("{detail}; giving up after {failed} attempts");
            return Err(ProofForumError::Unavailable(detail));
        }
        let backoff = FIRST_BACKOFF
            .saturating_mul(1 << (failed - 1).min(16))
            .min(MAX_BACKOFF);
        // A 503 may say how long to wait.
        let asked = response
            .and_then(|r| r.header_secs("retry-after"))
            .map(|s| Duration::from_secs_f64(s.clamp(0.0, MAX_BACKOFF.as_secs_f64())))
            .unwrap_or_default();
        let wait = backoff.max(asked);
        log::warn!(
            "{detail}; retrying in {:.0}s (attempt {} of {MAX_TRANSIENT_ATTEMPTS})",
            wait.as_secs_f64(),
            failed + 1
        );
        (self.sleep)(wait);
        Ok(())
    }

    fn wait_for_bucket(&self) {
        let resume_at = self
            .resume_at
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(wait) = resume_at.and_then(|at| at.checked_duration_since(Instant::now()))
            && !wait.is_zero()
        {
            (self.sleep)(wait);
        }
    }

    /// Notes an exhausted bucket so the next request waits for its reset.
    fn remember_bucket(&self, response: &HttpResponse) {
        if response.header_secs("x-ratelimit-remaining") == Some(0.0)
            && let Some(secs) = response.header_secs("x-ratelimit-reset-after")
        {
            let wait = Duration::from_secs_f64(secs.clamp(0.0, MAX_RATE_LIMIT_WAIT.as_secs_f64()));
            *self.resume_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + wait);
        }
    }
}

fn retry_after(response: &HttpResponse, json: &Value) -> Duration {
    let secs = json["retry_after"]
        .as_f64()
        .or_else(|| response.header_secs("retry-after"))
        .unwrap_or(1.0);
    Duration::from_secs_f64(secs.clamp(0.0, 3600.0))
}

/// The same for every attempt at posting one message, and different for any
/// other message: with `enforce_nonce`, Discord then posts a retried message
/// once and answers the retry with the message it already has.
fn nonce(post: &CustomerPostId, label: &str, photos: &[PhotoAttachment]) -> String {
    let mut hash = Sha256::new();
    for part in [post.0.as_bytes(), label.as_bytes()] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    for photo in photos {
        hash.update((photo.file_name.len() as u64).to_le_bytes());
        hash.update(photo.file_name.as_bytes());
        hash.update((photo.bytes.len() as u64).to_le_bytes());
        hash.update(&photo.bytes);
    }
    format!("{:x}", hash.finalize())[..25].to_owned()
}

fn customer_post(thread: &Value) -> Result<CustomerPost, ProofForumError> {
    Ok(CustomerPost {
        id: CustomerPostId(string_field(thread, "id")?),
        title: string_field(thread, "name")?,
        archived: thread["thread_metadata"]["archived"]
            .as_bool()
            .unwrap_or(false),
    })
}

/// A message as Discord returned it; `None` for an unknown message.
fn fetched_message(json: &Value) -> Result<Option<FetchedMessage>, ProofForumError> {
    if json.is_null() {
        return Ok(None);
    }
    Ok(Some(FetchedMessage {
        id: MessageId(string_field(json, "id")?),
        label: json["content"].as_str().unwrap_or_default().to_owned(),
        attachments: array(json, "attachments")?
            .iter()
            .map(|a| {
                Ok(FetchedAttachment {
                    id: AttachmentId(string_field(a, "id")?),
                    file_name: string_field(a, "filename")?,
                    size: a["size"].as_u64().unwrap_or_default(),
                    url: string_field(a, "url")?,
                })
            })
            .collect::<Result<_, ProofForumError>>()?,
    }))
}

fn string_field(value: &Value, field: &str) -> Result<String, ProofForumError> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| ProofForumError::Unexpected(format!("response without `{field}`")))
}

fn array(value: &Value, field: &str) -> Result<Vec<Value>, ProofForumError> {
    value[field]
        .as_array()
        .cloned()
        .ok_or_else(|| ProofForumError::Unexpected(format!("response without `{field}`")))
}

fn array_value(value: &Value) -> Result<Vec<Value>, ProofForumError> {
    value
        .as_array()
        .cloned()
        .ok_or_else(|| ProofForumError::Unexpected("response was not an array".into()))
}

fn content_type(file_name: &str) -> &'static str {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else {
        "application/octet-stream"
    }
}

/// `multipart/form-data` with `payload_json` and one `files[n]` part per photo.
fn multipart(payload: &Value, photos: &[PhotoAttachment]) -> Body {
    let boundary = format!(
        "bukti-kirim-{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    );
    let mut bytes = Vec::new();
    bytes.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\n\
             Content-Type: application/json\r\n\r\n{payload}\r\n"
        )
        .as_bytes(),
    );
    for (index, photo) in photos.iter().enumerate() {
        let name = photo.file_name.replace(['"', '\r', '\n'], "_");
        bytes.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[{index}]\"; \
                 filename=\"{name}\"\r\nContent-Type: {}\r\n\r\n",
                content_type(&name)
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&photo.bytes);
        bytes.extend_from_slice(b"\r\n");
    }
    bytes.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Body::Multipart { boundary, bytes }
}

impl SetupForum for DiscordProofForum {
    fn bot_identity(&self) -> Result<BotIdentity, ProofForumError> {
        let user = self.send(Method::GET, "/users/@me", Body::Empty)?;
        let user_id = string_field(&user, "id")?;
        // A Discord bot user's id is the application id used in its invite URL.
        Ok(BotIdentity {
            application_id: user_id.clone(),
            user_id,
            public: true,
        })
    }

    fn list_servers(&self) -> Result<Vec<DiscordServer>, ProofForumError> {
        let value = self.send(Method::GET, "/users/@me/guilds", Body::Empty)?;
        array_value(&value)?
            .iter()
            .map(|server| {
                Ok(DiscordServer {
                    id: string_field(server, "id")?,
                    name: string_field(server, "name")?,
                })
            })
            .collect::<Result<_, ProofForumError>>()
    }

    fn list_categories(&self, server_id: &str) -> Result<Vec<DiscordCategory>, ProofForumError> {
        let value = self.send(
            Method::GET,
            &format!("/guilds/{server_id}/channels"),
            Body::Empty,
        )?;
        array_value(&value)?
            .iter()
            .filter(|channel| channel["type"].as_i64() == Some(4))
            .map(|channel| {
                Ok(DiscordCategory {
                    id: string_field(channel, "id")?,
                    name: string_field(channel, "name")?,
                })
            })
            .collect::<Result<_, ProofForumError>>()
    }

    fn list_proof_forums(
        &self,
        server_id: &str,
        category_id: Option<&str>,
    ) -> Result<Vec<ProofForumCandidate>, ProofForumError> {
        let value = self.send(
            Method::GET,
            &format!("/guilds/{server_id}/channels"),
            Body::Empty,
        )?;
        array_value(&value)?
            .iter()
            .filter(|channel| {
                channel["type"].as_i64() == Some(15)
                    && category_id.is_none_or(|id| channel["parent_id"].as_str() == Some(id))
            })
            .map(|channel| {
                Ok(ProofForumCandidate {
                    id: string_field(channel, "id")?,
                    name: string_field(channel, "name")?,
                    category_id: channel["parent_id"].as_str().map(str::to_owned),
                })
            })
            .collect::<Result<_, ProofForumError>>()
    }

    fn check_permissions(
        &self,
        server_id: &str,
        forum_id: &str,
    ) -> Result<PermissionReport, ProofForumError> {
        let me = self.send(Method::GET, "/users/@me", Body::Empty)?;
        let bot_id = string_field(&me, "id")?;
        let member = self.send(
            Method::GET,
            &format!("/guilds/{server_id}/members/{bot_id}"),
            Body::Empty,
        )?;
        let roles = self.send(
            Method::GET,
            &format!("/guilds/{server_id}/roles"),
            Body::Empty,
        )?;
        let channel = self.send(Method::GET, &format!("/channels/{forum_id}"), Body::Empty)?;
        let everyone = roles
            .as_array()
            .and_then(|roles| {
                roles
                    .iter()
                    .find(|role| role["id"].as_str() == Some(server_id))
            })
            .and_then(|role| role["permissions"].as_str())
            .and_then(|bits| bits.parse::<u64>().ok())
            .unwrap_or_default();
        let mut permissions = everyone;
        let role_ids: std::collections::HashSet<_> = member["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|role| role.as_str())
            .collect();
        for role in roles.as_array().into_iter().flatten() {
            if role_ids.contains(role["id"].as_str().unwrap_or_default()) {
                permissions |= role["permissions"]
                    .as_str()
                    .and_then(|bits| bits.parse::<u64>().ok())
                    .unwrap_or_default();
            }
        }
        const ADMINISTRATOR: u64 = 1 << 3;
        if permissions & ADMINISTRATOR != 0 {
            return Ok(PermissionReport {
                missing: Vec::new(),
            });
        }
        // Discord applies channel overwrites in three layers, each removing its
        // denies before adding its allows: the @everyone overwrite (role id =
        // server id), then every overwrite for the bot's roles combined, then
        // the overwrite for the bot itself. A later layer wins over an
        // earlier one.
        let overwrites = channel["permission_overwrites"].as_array();
        let layer = |applies: &dyn Fn(i64, &str) -> bool| {
            let (mut allow, mut deny) = (0u64, 0u64);
            for overwrite in overwrites.into_iter().flatten() {
                let id = overwrite["id"].as_str().unwrap_or_default();
                let kind = overwrite["type"].as_i64().unwrap_or_default();
                if applies(kind, id) {
                    let bits = |key: &str| {
                        overwrite[key]
                            .as_str()
                            .and_then(|v| v.parse::<u64>().ok())
                            .unwrap_or_default()
                    };
                    allow |= bits("allow");
                    deny |= bits("deny");
                }
            }
            (allow, deny)
        };
        const ROLE: i64 = 0;
        const MEMBER: i64 = 1;
        for (allow, deny) in [
            layer(&|kind, id| kind == ROLE && id == server_id),
            layer(&|kind, id| kind == ROLE && id != server_id && role_ids.contains(id)),
            layer(&|kind, id| kind == MEMBER && id == bot_id),
        ] {
            permissions = (permissions & !deny) | allow;
        }
        let required = [
            ("View Channel", 1u64 << 10),
            ("Send Messages", 1u64 << 11),
            ("Attach Files", 1u64 << 15),
            ("Read Message History", 1u64 << 16),
            ("Create Public Threads", 1u64 << 35),
            ("Send Messages in Threads", 1u64 << 38),
        ];
        Ok(PermissionReport {
            missing: required
                .into_iter()
                .filter(|(_, bit)| permissions & bit == 0)
                .map(|(name, _)| name.to_owned())
                .collect(),
        })
    }
}

impl DiscordProofForum {
    fn list_posts(&self, forum_id: &str) -> Result<Vec<CustomerPost>, ProofForumError> {
        let active = self.send(
            Method::GET,
            &format!("/guilds/{}/threads/active", self.server_id),
            Body::Empty,
        )?;
        let mut posts = Vec::new();
        for thread in array(&active, "threads")? {
            if thread["parent_id"].as_str() == Some(forum_id) {
                posts.push(customer_post(&thread)?);
            }
        }
        let mut before: Option<String> = None;
        loop {
            let mut path = format!("/channels/{forum_id}/threads/archived/public?limit=100");
            if let Some(before) = &before {
                path.push_str(&format!(
                    "&before={}",
                    before.replace('+', "%2B").replace(':', "%3A")
                ));
            }
            let page = self.send(Method::GET, &path, Body::Empty)?;
            let threads = array(&page, "threads")?;
            for thread in &threads {
                let mut post = customer_post(thread)?;
                post.archived = true;
                if !posts.iter().any(|p| p.id == post.id) {
                    posts.push(post);
                }
            }
            let next = threads
                .last()
                .and_then(|t| t["thread_metadata"]["archive_timestamp"].as_str())
                .map(str::to_owned);
            match (page["has_more"].as_bool(), next) {
                (Some(true), Some(next)) if before.as_ref() != Some(&next) => before = Some(next),
                _ => break,
            }
        }
        Ok(posts)
    }
}

impl ProofForum for DiscordProofForum {
    fn list_customer_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        self.list_posts(&self.proof_forum_id)
    }

    fn list_supplier_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        let forum = self.supplier_proof_forum_id.as_deref().ok_or_else(|| {
            ProofForumError::Unexpected("Supplier Proof Forum is not configured".into())
        })?;
        self.list_posts(forum)
    }

    fn create_customer_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        let thread = self.send(
            Method::POST,
            &format!("/channels/{}/threads", self.proof_forum_id),
            Body::Json(json!({
                "name": title,
                "message": { "content": first_message, "allowed_mentions": { "parse": [] } },
            })),
        )?;
        customer_post(&thread)
    }

    fn create_supplier_post(
        &self,
        title: &str,
        first_message: &str,
    ) -> Result<CustomerPost, ProofForumError> {
        let forum = self.supplier_proof_forum_id.as_deref().ok_or_else(|| {
            ProofForumError::Unexpected("Supplier Proof Forum is not configured".into())
        })?;
        let thread = self.send(
            Method::POST,
            &format!("/channels/{forum}/threads"),
            Body::Json(json!({
                "name": title,
                "message": { "content": first_message, "allowed_mentions": { "parse": [] } },
            })),
        )?;
        customer_post(&thread)
    }

    fn rename_customer_post(
        &self,
        post: &CustomerPostId,
        title: &str,
    ) -> Result<(), ProofForumError> {
        self.send(
            Method::PATCH,
            &format!("/channels/{}", post.0),
            Body::Json(json!({ "name": title })),
        )?;
        Ok(())
    }

    fn post_message(
        &self,
        post: &CustomerPostId,
        label: &str,
        photos: &[PhotoAttachment],
    ) -> Result<PostedMessage, ProofForumError> {
        let payload = json!({
            "content": label,
            "allowed_mentions": { "parse": [] },
            "nonce": nonce(post, label, photos),
            "enforce_nonce": true,
            "attachments": photos
                .iter()
                .enumerate()
                .map(|(id, p)| json!({ "id": id, "filename": p.file_name }))
                .collect::<Vec<_>>(),
        });
        let message = self.send(
            Method::POST,
            &format!("/channels/{}/messages", post.0),
            multipart(&payload, photos),
        )?;
        // Discord returns the attachments in the order they were sent; it may
        // rewrite file names (spaces become underscores), so match by position.
        let attachments = array(&message, "attachments")?;
        if attachments.len() != photos.len() {
            return Err(ProofForumError::Unexpected(format!(
                "sent {} photos, Discord confirmed {}",
                photos.len(),
                attachments.len()
            )));
        }
        Ok(PostedMessage {
            message_id: MessageId(string_field(&message, "id")?),
            attachment_ids: attachments
                .iter()
                .map(|a| string_field(a, "id").map(AttachmentId))
                .collect::<Result<_, _>>()?,
        })
    }

    fn fetch_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
    ) -> Result<Option<FetchedMessage>, ProofForumError> {
        let json = self.send(
            Method::GET,
            &format!("/channels/{}/messages/{}", post.0, message.0),
            Body::Empty,
        )?;
        fetched_message(&json)
    }

    fn edit_message(
        &self,
        post: &CustomerPostId,
        message: &MessageId,
        label: &str,
    ) -> Result<Option<FetchedMessage>, ProofForumError> {
        let path = format!("/channels/{}/messages/{}", post.0, message.0);
        let edit = || Body::Json(json!({ "content": label, "allowed_mentions": { "parse": [] } }));
        let json = match self.send_or_refusal(Method::PATCH, &path, edit(), &[THREAD_ARCHIVED])? {
            Answer::Json(json) => json,
            Answer::Refused(_) => {
                // Discord refuses edits in an archived post: reopen it (as a
                // new message would), then edit.
                self.send(
                    Method::PATCH,
                    &format!("/channels/{}", post.0),
                    Body::Json(json!({ "archived": false })),
                )?;
                self.send(Method::PATCH, &path, edit())?
            }
        };
        fetched_message(&json)
    }

    /// Reads the server's boost tier: 10 MiB uploads, 50 MiB from tier 2,
    /// 100 MiB from tier 3. Anything unexpected keeps the default.
    fn upload_limits(&self) -> UploadLimits {
        let mut cached = self.limits.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(limits) = *cached {
            return limits;
        }
        let guild = self.send(
            Method::GET,
            &format!("/guilds/{}", self.server_id),
            Body::Empty,
        );
        // Only a real answer is remembered; a failure is asked again next time.
        let Some(tier) = guild.ok().and_then(|g| g["premium_tier"].as_u64()) else {
            return UploadLimits::default();
        };
        let limits = match tier {
            3 => UploadLimits::for_total(100 * 1024 * 1024),
            2 => UploadLimits::for_total(50 * 1024 * 1024),
            _ => UploadLimits::default(),
        };
        *cached = Some(limits);
        limits
    }

    fn download_attachment(&self, url: &str) -> Result<Option<Vec<u8>>, ProofForumError> {
        // The address is signed, so no bot token goes with it, and only
        // Discord's own CDN is ever asked.
        let on_cdn = url
            .strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?']).next())
            .is_some_and(|host| ATTACHMENT_HOSTS.contains(&host));
        if !on_cdn {
            return Err(ProofForumError::Unexpected(
                "attachment address is not on Discord's CDN".to_owned(),
            ));
        }
        let response = self
            .transport
            .send(HttpRequest {
                method: Method::GET,
                url: url.to_owned(),
                headers: Vec::new(),
                body: Vec::new(),
            })
            .map_err(|error| {
                ProofForumError::Unavailable(format!("attachment download: {error}"))
            })?;
        match response.status {
            200..=299 => Ok(Some(response.body)),
            401 | 403 | 404 | 410 => Ok(None),
            status => Err(ProofForumError::Unavailable(format!(
                "attachment download answered HTTP {status}"
            ))),
        }
    }

    fn customer_post_url(&self, post: &CustomerPostId) -> String {
        discord_post_url(&self.server_id, post)
    }
}
