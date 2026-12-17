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
    CustomerPostId, MessageId, PhotoAttachment, ProofForum, ProofForumError,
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
