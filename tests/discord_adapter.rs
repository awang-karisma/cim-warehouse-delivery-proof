//! The real Discord adapter against recorded HTTP responses
//! (`tests/fixtures/discord/*.http`), replayed through a scripted transport:
//! no network. Covers what can't be provoked reliably on the live test server:
//! rate limits, retries with backoff, and the 401/403/404 mapping. Waits go
//! through a recording sleep, so nothing actually sleeps.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use warehouse_delivery_proof::proof_forum::discord::{
    DiscordProofForum, HttpRequest, HttpResponse, Transport,
};
use warehouse_delivery_proof::proof_forum::{
    CustomerPostId, MessageId, PhotoAttachment, ProofForum, ProofForumError, SetupForum,
    UploadLimits,
};

const TOKEN: &str = "MTIzNDU2Nzg5MDEyMzQ1Njc4.GabcDE.not-a-real-token-but-shaped-like-one";

/// A response as recorded: `HTTP/2 <status>`, headers, a blank line, the
/// body. Leading `#` lines say where it came from.
fn recorded(name: &str) -> HttpResponse {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/discord")
        .join(format!("{name}.http"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let text: String = text
        .lines()
        .skip_while(|l| l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let (head, body) = text.split_once("\n\n").unwrap_or((&text, ""));
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("{path:?}: no status line"));
    let headers = lines
        .map(|l| {
            let (name, value) = l.split_once(':').expect("header line");
            (name.trim().to_owned(), value.trim().to_owned())
        })
        .collect();
    HttpResponse {
        status,
        headers,
        body: body.as_bytes().to_vec(),
    }
}

/// Answers each request with the next scripted outcome and remembers the
/// requests it saw.
#[derive(Default)]
struct Script {
    outcomes: Mutex<VecDeque<Result<HttpResponse, String>>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl Transport for Script {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        self.requests.lock().unwrap().push(request);
        self.outcomes
            .lock()
            .unwrap()
            .pop_front()
            .expect("more requests than scripted responses")
    }
}

struct Setup {
    forum: DiscordProofForum,
    script: Arc<Script>,
    sleeps: Arc<Mutex<Vec<Duration>>>,
}

impl Setup {
    fn new(outcomes: Vec<Result<HttpResponse, String>>) -> Self {
        let script = Arc::new(Script {
            outcomes: Mutex::new(outcomes.into()),
            ..Script::default()
        });
        let sleeps = Arc::new(Mutex::new(Vec::new()));
        let recorder = sleeps.clone();
        let forum = DiscordProofForum::new(TOKEN, "1300000000000000000", "1300000000000000009")
            .with_transport(script.clone())
            .with_sleep(Arc::new(move |d| recorder.lock().unwrap().push(d)));
        Self {
            forum,
            script,
            sleeps,
        }
    }

    fn responses(names: &[&str]) -> Self {
        Self::new(names.iter().map(|n| Ok(recorded(n))).collect())
    }

    fn sleeps(&self) -> Vec<Duration> {
        self.sleeps.lock().unwrap().clone()
    }

    fn request_count(&self) -> usize {
        self.script.requests.lock().unwrap().len()
    }

    fn fetch(
        &self,
    ) -> Result<Option<warehouse_delivery_proof::proof_forum::FetchedMessage>, ProofForumError>
    {
        self.forum.fetch_message(
            &CustomerPostId("1300000000000000001".into()),
            &MessageId("1300000000000000002".into()),
        )
    }

    fn post(
        &self,
    ) -> Result<warehouse_delivery_proof::proof_forum::PostedMessage, ProofForumError> {
        self.forum.post_message(
            &CustomerPostId("1300000000000000001".into()),
            "17 Desember 2026",
            &[PhotoAttachment {
                file_name: "IMG_0001.jpg".into(),
                bytes: b"jpeg bytes".to_vec(),
            }],
        )
    }
}

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

// ------------------------------------------------------------- rate limits

#[test]
fn a_429_is_waited_out_for_its_retry_after_then_retried() {
    let setup = Setup::responses(&["429-rate-limited", "200-message"]);

    let fetched = setup.fetch().unwrap().expect("message exists");

    assert_eq!(fetched.label, "17 Desember 2026");
    assert_eq!(setup.request_count(), 2);
    // The body's precise `retry_after` (1.5 s), not the rounded header (2 s).
    assert_eq!(setup.sleeps(), [secs(1.5)]);
}

#[test]
fn a_global_429_is_waited_out_too() {
    let setup = Setup::responses(&["429-global", "200-message"]);

    setup.fetch().unwrap().expect("message exists");

    assert_eq!(setup.sleeps(), [secs(0.75)]);
}

#[test]
fn a_429_asking_for_a_long_wait_is_unavailable_without_sleeping() {
    let setup = Setup::responses(&["429-too-long"]);

    let error = setup.fetch().unwrap_err();

    assert!(
        matches!(error, ProofForumError::Unavailable(_)),
        "{error:?}"
    );
    assert!(setup.sleeps().is_empty());
    assert_eq!(setup.request_count(), 1);
}

#[test]
fn repeated_429s_give_up_as_unavailable() {
    let setup = Setup::responses(&["429-rate-limited"; 10]);

    let error = setup.fetch().unwrap_err();

    assert!(
        matches!(error, ProofForumError::Unavailable(_)),
        "{error:?}"
    );
    assert!(
        setup.request_count() < 10,
        "gives up before the script runs out"
    );
}

#[test]
fn an_exhausted_bucket_is_waited_out_before_the_next_request_only() {
    let setup = Setup::responses(&["200-bucket-exhausted", "200-message"]);

    setup.fetch().unwrap();
    assert!(setup.sleeps().is_empty(), "no wait after the last request");
    setup.fetch().unwrap();

    let sleeps = setup.sleeps();
    assert_eq!(sleeps.len(), 1, "{sleeps:?}");
    assert!(
        sleeps[0] <= secs(2.0) && sleeps[0] > secs(1.5),
        "waits out X-RateLimit-Reset-After (2 s): {sleeps:?}"
    );
}

// --------------------------------------------------------- transient errors

#[test]
fn network_errors_and_5xx_are_retried_with_growing_backoff() {
    let setup = Setup::new(vec![
        Err("connection reset by peer".into()),
        Ok(recorded("502-bad-gateway")),
        Ok(recorded("503-unavailable")),
        Ok(recorded("200-message")),
    ]);

    setup.fetch().unwrap().expect("message exists");

    assert_eq!(setup.request_count(), 4);
    assert_eq!(setup.sleeps(), [secs(1.0), secs(2.0), secs(4.0)]);
}

#[test]
fn persistent_transient_failures_give_up_as_unavailable() {
    let setup = Setup::responses(&["503-unavailable"; 10]);

    let error = setup.fetch().unwrap_err();

    let ProofForumError::Unavailable(detail) = &error else {
        panic!("{error:?}")
    };
    assert!(detail.contains("503"), "{detail}");
    assert_eq!(setup.request_count(), 5);
    assert_eq!(setup.sleeps(), [secs(1.0), secs(2.0), secs(4.0), secs(8.0)]);
}

#[test]
fn a_retried_post_sends_the_same_nonce_so_discord_posts_it_once() {
    let setup = Setup::responses(&["503-unavailable", "200-message"]);

    setup.post().unwrap();

    let requests = setup.script.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let payload = |r: &HttpRequest| {
        let body = String::from_utf8_lossy(&r.body).into_owned();
        let start = body.find('{').unwrap();
        let end = body[start..].find("\r\n").unwrap() + start;
        serde_json::from_str::<serde_json::Value>(&body[start..end]).unwrap()
    };
    let (first, second) = (payload(&requests[0]), payload(&requests[1]));
    assert_eq!(first["enforce_nonce"], true);
    let nonce = first["nonce"].as_str().expect("a nonce");
    assert!(!nonce.is_empty() && nonce.len() <= 25, "{nonce}");
    assert_eq!(second["nonce"], first["nonce"]);
}

// ------------------------------------------------------- failure mapping

#[test]
fn a_rejected_token_is_unauthorized_and_not_retried() {
    let setup = Setup::responses(&["401-unauthorized"]);

    assert_eq!(
        setup.forum.list_customer_posts(),
        Err(ProofForumError::Unauthorized)
    );
    assert_eq!(setup.request_count(), 1);
    assert!(setup.sleeps().is_empty());
}

#[test]
fn renaming_customer_post_patches_the_thread_title() {
    let setup = Setup::new(vec![Ok(HttpResponse {
        status: 200,
        headers: vec![],
        body: b"{}".to_vec(),
    })]);
    setup
        .forum
        .rename_customer_post(&CustomerPostId("123".into()), "New name")
        .unwrap();
    let requests = setup.script.requests.lock().unwrap();
    assert_eq!(requests[0].method.as_str(), "PATCH");
    assert!(requests[0].url.ends_with("/channels/123"));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&requests[0].body).unwrap(),
        serde_json::json!({"name":"New name"})
    );
}

#[test]
fn a_missing_permission_is_its_own_error_and_not_retried() {
    let setup = Setup::responses(&["403-missing-permissions"]);

    assert_eq!(setup.post(), Err(ProofForumError::MissingPermission));
    assert_eq!(setup.request_count(), 1);
    assert!(setup.sleeps().is_empty());
}

#[test]
fn a_deleted_proof_forum_is_not_found_and_not_retried() {
    let setup = Setup::responses(&["404-unknown-channel"]);

    assert_eq!(
        setup
            .forum
            .create_customer_post("Puskesmas Ubung", "Puskesmas Ubung"),
        Err(ProofForumError::NotFound)
    );
    assert_eq!(setup.request_count(), 1);
    assert!(setup.sleeps().is_empty());
}

#[test]
fn an_unknown_message_fetches_as_none() {
    let setup = Setup::responses(&["404-unknown-message"]);

    assert_eq!(setup.fetch(), Ok(None));
}

#[test]
fn editing_a_label_patches_only_the_message_content() {
    let setup = Setup::responses(&["200-message"]);

    let edited = setup
        .forum
        .edit_message(
            &CustomerPostId("1300000000000000001".into()),
            &MessageId("1300000000000000002".into()),
            "17 Desember 2026\nKurir: BSA",
        )
        .unwrap();

    assert!(edited.is_some());
    let requests = setup.script.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method.as_str(), "PATCH");
    assert!(
        requests[0]
            .url
            .ends_with("/channels/1300000000000000001/messages/1300000000000000002")
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&requests[0].body).unwrap(),
        serde_json::json!({
            "content": "17 Desember 2026\nKurir: BSA",
            "allowed_mentions": { "parse": [] },
        })
    );
}

#[test]
fn editing_in_an_archived_post_reopens_it_then_edits() {
    let setup = Setup::new(vec![
        Ok(recorded("400-thread-archived")),
        json_response(serde_json::json!({ "id": "1300000000000000001" })),
        Ok(recorded("200-message")),
    ]);

    let edited = setup
        .forum
        .edit_message(
            &CustomerPostId("1300000000000000001".into()),
            &MessageId("1300000000000000002".into()),
            "17 Desember 2026",
        )
        .unwrap();

    assert!(edited.is_some());
    let requests = setup.script.requests.lock().unwrap();
    let shown: Vec<_> = requests
        .iter()
        .map(|r| {
            (
                r.method.as_str().to_owned(),
                r.url.rsplit("/v10").next().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "PATCH".into(),
                "/channels/1300000000000000001/messages/1300000000000000002".into()
            ),
            ("PATCH".into(), "/channels/1300000000000000001".into()),
            (
                "PATCH".into(),
                "/channels/1300000000000000001/messages/1300000000000000002".into()
            ),
        ]
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&requests[1].body).unwrap(),
        serde_json::json!({ "archived": false })
    );
}

#[test]
fn editing_an_unknown_message_is_none() {
    let setup = Setup::responses(&["404-unknown-message"]);

    let edited = setup.forum.edit_message(
        &CustomerPostId("1300000000000000001".into()),
        &MessageId("1300000000000000002".into()),
        "17 Desember 2026",
    );

    assert_eq!(edited, Ok(None));
}

// ---------------------------------------------------------------- the token

#[test]
fn the_token_is_sent_but_never_shown() {
    let setup = Setup::new(vec![
        Err("tls error talking to discord.com".into()),
        Ok(recorded("401-unauthorized")),
    ]);

    let error = setup.forum.list_customer_posts().unwrap_err();

    let requests = setup.script.requests.lock().unwrap();
    let auth = requests[0]
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.clone());
    assert_eq!(auth, Some(format!("Bot {TOKEN}")));
    for shown in [
        format!("{error}"),
        format!("{error:?}"),
        format!("{:?}", setup.forum),
        format!("{:?}", requests[0]),
    ] {
        assert!(!shown.contains(TOKEN), "token leaked: {shown}");
    }
}

// ------------------------------------------------------ permission overwrites
//
// `check_permissions` asks for the bot (`/users/@me`), its server member, the
// server's roles and the Proof Forum channel, in that order. These answers
// follow Discord's documented shapes; ids are made up.

const SERVER: &str = "1300000000000000000";
const FORUM: &str = "1300000000000000009";
const BOT: &str = "1300000000000000100";
const BOT_ROLE: &str = "1300000000000000200";
const OTHER_ROLE: &str = "1300000000000000201";

const VIEW_CHANNEL: u64 = 1 << 10;
const SEND_MESSAGES: u64 = 1 << 11;
const ATTACH_FILES: u64 = 1 << 15;
const READ_MESSAGE_HISTORY: u64 = 1 << 16;
const CREATE_PUBLIC_THREADS: u64 = 1 << 35;
const SEND_MESSAGES_IN_THREADS: u64 = 1 << 38;
const ALL_NEEDED: u64 = VIEW_CHANNEL
    | SEND_MESSAGES
    | ATTACH_FILES
    | READ_MESSAGE_HISTORY
    | CREATE_PUBLIC_THREADS
    | SEND_MESSAGES_IN_THREADS;
const ADMINISTRATOR: u64 = 1 << 3;

fn json_response(body: serde_json::Value) -> Result<HttpResponse, String> {
    Ok(HttpResponse {
        status: 200,
        headers: vec![("content-type".into(), "application/json".into())],
        body: body.to_string().into_bytes(),
    })
}

/// `everyone` and `bot_role` are the server-wide role permissions; the bot
/// holds `BOT_ROLE` only. `overwrites` are `(id, type, allow, deny)`, type 0
/// for a role and 1 for a member.
fn permissions_with(
    everyone: u64,
    bot_role: u64,
    overwrites: &[(&str, u8, u64, u64)],
) -> warehouse_delivery_proof::proof_forum::PermissionReport {
    let overwrites: Vec<_> = overwrites
        .iter()
        .map(|(id, kind, allow, deny)| {
            serde_json::json!({
                "id": id, "type": kind,
                "allow": allow.to_string(), "deny": deny.to_string(),
            })
        })
        .collect();
    let setup = Setup::new(vec![
        json_response(serde_json::json!({"id": BOT, "username": "bukti-kirim", "bot": true})),
        json_response(serde_json::json!({"user": {"id": BOT}, "roles": [BOT_ROLE]})),
        json_response(serde_json::json!([
            {"id": SERVER, "name": "@everyone", "permissions": everyone.to_string()},
            {"id": BOT_ROLE, "name": "Bukti Kirim", "permissions": bot_role.to_string()},
            {"id": OTHER_ROLE, "name": "Staff", "permissions": ALL_NEEDED.to_string()},
        ])),
        json_response(serde_json::json!({
            "id": FORUM, "type": 15, "guild_id": SERVER,
            "permission_overwrites": overwrites,
        })),
    ]);
    setup.forum.check_permissions(SERVER, FORUM).unwrap()
}

#[test]
fn server_wide_role_permissions_are_sufficient_without_overwrites() {
    assert!(permissions_with(0, ALL_NEEDED, &[]).sufficient());
}

#[test]
fn a_missing_server_permission_is_reported_by_name() {
    let report = permissions_with(0, ALL_NEEDED & !ATTACH_FILES, &[]);

    assert_eq!(report.missing, vec!["Attach Files".to_owned()]);
}

#[test]
fn the_bots_own_overwrite_denies_what_everyone_allows() {
    let report = permissions_with(
        0,
        ALL_NEEDED,
        &[(SERVER, 0, SEND_MESSAGES, 0), (BOT, 1, 0, SEND_MESSAGES)],
    );

    assert_eq!(report.missing, vec!["Send Messages".to_owned()]);
}

#[test]
fn a_role_overwrite_denies_what_the_everyone_overwrite_allows() {
    let report = permissions_with(
        0,
        ALL_NEEDED,
        &[(SERVER, 0, ATTACH_FILES, 0), (BOT_ROLE, 0, 0, ATTACH_FILES)],
    );

    assert_eq!(report.missing, vec!["Attach Files".to_owned()]);
}

#[test]
fn a_role_overwrite_allows_what_the_everyone_overwrite_denies() {
    let report = permissions_with(
        0,
        ALL_NEEDED,
        &[(SERVER, 0, 0, VIEW_CHANNEL), (BOT_ROLE, 0, VIEW_CHANNEL, 0)],
    );

    assert!(report.sufficient(), "{:?}", report.missing);
}

#[test]
fn the_bots_own_overwrite_allows_what_its_role_overwrite_denies() {
    let report = permissions_with(
        0,
        ALL_NEEDED,
        &[(BOT_ROLE, 0, 0, SEND_MESSAGES), (BOT, 1, SEND_MESSAGES, 0)],
    );

    assert!(report.sufficient(), "{:?}", report.missing);
}

#[test]
fn overwrites_for_roles_the_bot_lacks_are_ignored() {
    let report = permissions_with(0, ALL_NEEDED, &[(OTHER_ROLE, 0, 0, ALL_NEEDED)]);

    assert!(report.sufficient(), "{:?}", report.missing);
}

#[test]
fn an_administrator_ignores_overwrites() {
    let report = permissions_with(ADMINISTRATOR, 0, &[(SERVER, 0, 0, ALL_NEEDED)]);

    assert!(report.sufficient(), "{:?}", report.missing);
}

#[test]
fn upload_limits_follow_the_servers_boost_tier_and_are_asked_once() {
    let setup = Setup::new(vec![json_response(
        serde_json::json!({"id": "1300000000000000000", "premium_tier": 2}),
    )]);

    let limits = setup.forum.upload_limits();

    assert_eq!(limits.max_attachments, 10);
    assert!(limits.max_bytes > 49 * 1024 * 1024 && limits.max_bytes <= 50 * 1024 * 1024);
    assert_eq!(setup.forum.upload_limits(), limits);
    assert_eq!(setup.request_count(), 1);
}

#[test]
fn upload_limits_fall_back_to_the_default_when_discord_cant_say() {
    let setup = Setup::responses(&["403-missing-permissions"]);

    assert_eq!(setup.forum.upload_limits(), UploadLimits::default());
}

// ------------------------------------------------------------- attachments

fn bytes_response(status: u16, body: &[u8]) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.to_vec(),
    }
}

#[test]
fn a_fetched_attachment_carries_its_cdn_address() {
    let setup = Setup::responses(&["200-message"]);

    let fetched = setup.fetch().unwrap().expect("message exists");

    assert!(
        fetched.attachments[0]
            .url
            .starts_with("https://cdn.discordapp.com/attachments/")
    );
}

#[test]
fn downloading_an_attachment_sends_no_bot_token() {
    let setup = Setup::new(vec![Ok(bytes_response(200, b"jpeg bytes"))]);
    let url = "https://cdn.discordapp.com/attachments/1/2/a.jpg?ex=1&is=2&hm=3";

    let bytes = setup.forum.download_attachment(url).unwrap();

    assert_eq!(bytes, Some(b"jpeg bytes".to_vec()));
    let requests = setup.script.requests.lock().unwrap();
    assert_eq!(requests[0].url, url);
    assert!(requests[0].headers.is_empty(), "{:?}", requests[0]);
}

#[test]
fn an_expired_attachment_address_downloads_as_none() {
    for status in [403, 404] {
        let setup = Setup::new(vec![Ok(bytes_response(status, b"expired"))]);
        let url = "https://cdn.discordapp.com/attachments/1/2/a.jpg";
        assert_eq!(setup.forum.download_attachment(url).unwrap(), None);
    }
}

#[test]
fn an_address_outside_discords_cdn_is_never_requested() {
    let setup = Setup::new(vec![]);
    for url in [
        "https://example.com/a.jpg",
        "http://cdn.discordapp.com/a.jpg",
        "https://cdn.discordapp.com.evil.test/a.jpg",
    ] {
        assert!(setup.forum.download_attachment(url).is_err(), "{url}");
    }
    assert_eq!(setup.request_count(), 0);
}
