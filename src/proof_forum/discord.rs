//! The production Proof Forum: Discord's REST API with a bot token, no
//! gateway connection. Blocking; run it off the UI thread.
//!
//! Rate limits: a 429 is waited out (Discord's `retry_after`) and retried, and
//! an exhausted bucket (`X-RateLimit-Remaining: 0`) is waited out before the
//! next request. Backoff on network errors and 5xx is ticket 08.

use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use ureq::http::{Method, Request, Response};

use super::{
    AttachmentId, CustomerPost, CustomerPostId, FetchedAttachment, FetchedMessage, MessageId,
    PhotoAttachment, PostedMessage, ProofForum, ProofForumError,
};

const API_BASE: &str = "https://discord.com/api/v10";
/// Discord's JSON error code for a message that no longer exists.
const UNKNOWN_MESSAGE: i64 = 10008;
const MAX_RATE_LIMIT_RETRIES: u32 = 5;
/// A longer wait than this is reported as unavailable rather than slept through.
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);

/// Where the bot posts: its token, the server and the Proof Forum channel.
pub struct DiscordProofForum {
    agent: ureq::Agent,
    token: String,
    server_id: String,
    proof_forum_id: String,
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

enum Body {
    Empty,
    Json(Value),
    Multipart { boundary: String, bytes: Vec<u8> },
}

impl DiscordProofForum {
    pub fn new(token: &str, server_id: &str, proof_forum_id: &str) -> Self {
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
        Self {
            agent,
            token: token.trim().to_owned(),
            server_id: server_id.trim().to_owned(),
            proof_forum_id: proof_forum_id.trim().to_owned(),
        }
    }

    fn send(&self, method: Method, path: &str, body: Body) -> Result<Value, ProofForumError> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut response = self.send_once(method.clone(), path, &body)?;
            let status = response.status().as_u16();
            let text = response
                .body_mut()
                .with_config()
                .limit(16 * 1024 * 1024)
                .read_to_string()
                .map_err(|e| ProofForumError::Unavailable(e.to_string()))?;
            let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if status == 429 {
                let wait = retry_after(&response, &json);
                if attempt > MAX_RATE_LIMIT_RETRIES || wait > MAX_RATE_LIMIT_WAIT {
                    return Err(ProofForumError::Unavailable(format!(
                        "rate limited for {}s",
                        wait.as_secs()
                    )));
                }
                thread::sleep(wait);
                continue;
            }
            wait_out_exhausted_bucket(&response);
            return match status {
                200..=299 => Ok(json),
                401 => Err(ProofForumError::Unauthorized),
                403 => Err(ProofForumError::MissingPermission),
                404 if json["code"].as_i64() == Some(UNKNOWN_MESSAGE) => Ok(Value::Null),
                404 => Err(ProofForumError::NotFound),
                500..=599 => Err(ProofForumError::Unavailable(format!("HTTP {status}"))),
                _ => Err(ProofForumError::Unexpected(format!(
                    "HTTP {status} on {method} {path}: {}",
                    json["message"].as_str().unwrap_or("")
                ))),
            };
        }
    }

    fn send_once(
        &self,
        method: Method,
        path: &str,
        body: &Body,
    ) -> Result<Response<ureq::Body>, ProofForumError> {
        let request = Request::builder()
            .method(method)
            .uri(format!("{API_BASE}{path}"))
            .header("Authorization", format!("Bot {}", self.token));
        let result = match body {
            Body::Empty => self.agent.run(request.body(()).map_err(unexpected)?),
            Body::Json(value) => self.agent.run(
                request
                    .header("Content-Type", "application/json")
                    .body(value.to_string())
                    .map_err(unexpected)?,
            ),
            Body::Multipart { boundary, bytes } => self.agent.run(
                request
                    .header(
                        "Content-Type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(bytes.as_slice())
                    .map_err(unexpected)?,
            ),
        };
        result.map_err(|e| ProofForumError::Unavailable(e.to_string()))
    }
}

fn unexpected(e: impl std::fmt::Display) -> ProofForumError {
    ProofForumError::Unexpected(e.to_string())
}

fn header_secs(response: &Response<ureq::Body>, name: &str) -> Option<f64> {
    response.headers().get(name)?.to_str().ok()?.parse().ok()
}

fn retry_after(response: &Response<ureq::Body>, json: &Value) -> Duration {
    let secs = json["retry_after"]
        .as_f64()
        .or_else(|| header_secs(response, "retry-after"))
        .unwrap_or(1.0);
    Duration::from_secs_f64(secs.clamp(0.0, 3600.0))
}

fn wait_out_exhausted_bucket(response: &Response<ureq::Body>) {
    if header_secs(response, "x-ratelimit-remaining") == Some(0.0)
        && let Some(secs) = header_secs(response, "x-ratelimit-reset-after")
    {
        thread::sleep(Duration::from_secs_f64(secs.clamp(0.0, 60.0)));
    }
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

impl ProofForum for DiscordProofForum {
    fn list_customer_posts(&self) -> Result<Vec<CustomerPost>, ProofForumError> {
        let active = self.send(
            Method::GET,
            &format!("/guilds/{}/threads/active", self.server_id),
            Body::Empty,
        )?;
        let mut posts = Vec::new();
        for thread in array(&active, "threads")? {
            if thread["parent_id"].as_str() == Some(&self.proof_forum_id) {
                posts.push(customer_post(&thread)?);
            }
        }
        let mut before: Option<String> = None;
        loop {
            let mut path = format!(
                "/channels/{}/threads/archived/public?limit=100",
                self.proof_forum_id
            );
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

    fn post_message(
        &self,
        post: &CustomerPostId,
        label: &str,
        photos: &[PhotoAttachment],
    ) -> Result<PostedMessage, ProofForumError> {
        let payload = json!({
            "content": label,
            "allowed_mentions": { "parse": [] },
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
        if json.is_null() {
            return Ok(None);
        }
        Ok(Some(FetchedMessage {
            id: MessageId(string_field(&json, "id")?),
            label: json["content"].as_str().unwrap_or_default().to_owned(),
            attachments: array(&json, "attachments")?
                .iter()
                .map(|a| {
                    Ok(FetchedAttachment {
                        id: AttachmentId(string_field(a, "id")?),
                        file_name: string_field(a, "filename")?,
                        size: a["size"].as_u64().unwrap_or_default(),
                    })
                })
                .collect::<Result<_, ProofForumError>>()?,
        }))
    }
}
