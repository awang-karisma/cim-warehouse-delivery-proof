//! One contract suite for the Proof Forum port, run against two
//! implementations: the in-memory fake (always) and the real Discord REST
//! adapter on the live test server (only when the test credentials are in the
//! environment). Running the same assertions against both keeps the fake true
//! to Discord, so the engine tests built on the fake can be trusted.
//!
//! Live credentials (never commit or log them):
//! - `BUKTI_KIRIM_TEST_DISCORD_TOKEN`: the test-only bot's token
//! - `BUKTI_KIRIM_TEST_SERVER_ID`: the test Discord server (guild) id
//! - `BUKTI_KIRIM_TEST_PROOF_FORUM_ID`: the Proof Forum channel id on it
//!
//! Live tests title their Customer Posts with a unique run prefix and run one
//! at a time.

use std::io::Write;
use std::sync::{Mutex, Once, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use warehouse_delivery_proof::proof_forum::discord::DiscordProofForum;
use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;
use warehouse_delivery_proof::proof_forum::{
    CustomerPostId, MessageId, PhotoAttachment, ProofForum, ProofForumError,
};

const TOKEN_VAR: &str = "BUKTI_KIRIM_TEST_DISCORD_TOKEN";
const SERVER_VAR: &str = "BUKTI_KIRIM_TEST_SERVER_ID";
const FORUM_VAR: &str = "BUKTI_KIRIM_TEST_PROOF_FORUM_ID";

/// What a contract test needs besides the port itself.
trait Harness {
    fn forum(&self) -> &dyn ProofForum;
    /// Archives a Customer Post the way Discord does after inactivity. Test
    /// support only: the app never archives.
    fn archive(&self, post: &CustomerPostId);
    /// A Customer Post title unique to this test run.
    fn title(&self, customer: &str) -> String;
    /// The Discord server (guild) the Proof Forum is on.
    fn server_id(&self) -> String;
}

struct FakeHarness(FakeProofForum);

impl Harness for FakeHarness {
    fn forum(&self) -> &dyn ProofForum {
        &self.0
    }
    fn archive(&self, post: &CustomerPostId) {
        self.0.archive(post);
    }
    fn title(&self, customer: &str) -> String {
        customer.to_owned()
    }
    fn server_id(&self) -> String {
        warehouse_delivery_proof::proof_forum::fake::SERVER_ID.to_owned()
    }
}

struct LiveHarness {
    forum: DiscordProofForum,
    token: String,
    server_id: String,
    run_prefix: String,
}

/// Live tests run one at a time, to stay within Discord's rate limits.
static ONE_LIVE_TEST_AT_A_TIME: Mutex<()> = Mutex::new(());

fn run_prefix() -> &'static str {
    static PREFIX: OnceLock<String> = OnceLock::new();
    PREFIX.get_or_init(|| {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        format!("bk-test-{secs}-{}", std::process::id())
    })
}

impl LiveHarness {
    fn from_env() -> Option<Self> {
        let var = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        match (var(TOKEN_VAR), var(SERVER_VAR), var(FORUM_VAR)) {
            (Some(token), Some(server), Some(forum)) => Some(Self {
                forum: DiscordProofForum::new(&token, &server, &forum),
                token,
                server_id: server.trim().to_owned(),
                run_prefix: run_prefix().to_owned(),
            }),
            _ => {
                static NOTICE: Once = Once::new();
                NOTICE.call_once(|| {
                    // Written straight to stderr so `cargo test` shows it
                    // even though the skipped tests pass.
                    let _ = writeln!(
                        std::io::stderr(),
                        "skipping live Discord Proof Forum tests: set {TOKEN_VAR}, \
                         {SERVER_VAR} and {FORUM_VAR} to run them against the test server"
                    );
                });
                None
            }
        }
    }
}

impl Harness for LiveHarness {
    fn forum(&self) -> &dyn ProofForum {
        &self.forum
    }
    fn archive(&self, post: &CustomerPostId) {
        let response = ureq::patch(format!("https://discord.com/api/v10/channels/{}", post.0))
            .header("Authorization", format!("Bot {}", self.token.trim()))
            .header("Content-Type", "application/json")
            .send(r#"{"archived":true}"#);
        if let Err(e) = response {
            panic!("could not archive test Customer Post {}: {e}", post.0);
        }
    }
    fn title(&self, customer: &str) -> String {
        format!("{} {customer}", self.run_prefix)
    }
    fn server_id(&self) -> String {
        self.server_id.clone()
    }
}

fn photo(file_name: &str, fixture: &str) -> PhotoAttachment {
    let path = format!("{}/tests/fixtures/{fixture}", env!("CARGO_MANIFEST_DIR"));
    PhotoAttachment {
        file_name: file_name.to_owned(),
        bytes: std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")),
    }
}

// ---------------------------------------------------------------- contract

fn created_customer_post_is_listed_with_its_exact_title(h: &dyn Harness) {
    let title = h.title("Puskesmas Ubung");
    let created = h
        .forum()
        .create_customer_post(&title, "Puskesmas Ubung")
        .unwrap();
    assert_eq!(created.title, title);
    assert!(!created.archived);

    let listed = h.forum().list_customer_posts().unwrap();
    let found: Vec<_> = listed.iter().filter(|p| p.id == created.id).collect();
    assert_eq!(found.len(), 1, "{listed:?}");
    assert_eq!(found[0].title, title);
    assert!(!found[0].archived);
}

fn archived_customer_posts_are_listed(h: &dyn Harness) {
    let title = h.title("RS Sanglah");
    let created = h
        .forum()
        .create_customer_post(&title, "RS Sanglah")
        .unwrap();
    h.archive(&created.id);

    let listed = h.forum().list_customer_posts().unwrap();
    let found = listed
        .iter()
        .find(|p| p.id == created.id)
        .unwrap_or_else(|| panic!("archived post missing from {listed:?}"));
    assert_eq!(found.title, title);
    assert!(found.archived);
}

fn message_carries_its_label_and_photos_in_order(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Apotek Kimia Farma"), "Apotek Kimia Farma")
        .unwrap();
    let photos = [
        photo("IMG_0001.jpg", "red-8x6.jpg"),
        photo("IMG_0002.png", "green-6x8.png"),
    ];
    let posted = h
        .forum()
        .post_message(&post.id, "17 Desember 2026", &photos)
        .unwrap();
    assert_eq!(posted.attachment_ids.len(), 2);

    let fetched = h
        .forum()
        .fetch_message(&post.id, &posted.message_id)
        .unwrap()
        .expect("posted message exists");
    assert_eq!(fetched.id, posted.message_id);
    assert_eq!(fetched.label, "17 Desember 2026");
    let attachments: Vec<_> = fetched
        .attachments
        .iter()
        .map(|a| (a.id.clone(), a.file_name.as_str(), a.size))
        .collect();
    assert_eq!(
        attachments,
        [
            (
                posted.attachment_ids[0].clone(),
                "IMG_0001.jpg",
                photos[0].bytes.len() as u64
            ),
            (
                posted.attachment_ids[1].clone(),
                "IMG_0002.png",
                photos[1].bytes.len() as u64
            ),
        ]
    );
}

fn posting_into_an_archived_customer_post_works(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Toko Sinar Jaya"), "Toko Sinar Jaya")
        .unwrap();
    h.archive(&post.id);

    let posted = h
        .forum()
        .post_message(
            &post.id,
            "1 Januari 2026",
            &[photo("IMG_0003.jpg", "blue-8x6.jpg")],
        )
        .unwrap();
    let fetched = h
        .forum()
        .fetch_message(&post.id, &posted.message_id)
        .unwrap()
        .expect("posted message exists");
    assert_eq!(fetched.label, "1 Januari 2026");
    assert_eq!(fetched.attachments.len(), 1);
}

fn a_fetched_attachment_downloads_to_the_photo_that_was_posted(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Toko Download"), "Toko Download")
        .unwrap();
    let photos = [photo("IMG_0004.jpg", "red-8x6.jpg")];
    let posted = h
        .forum()
        .post_message(&post.id, "2 Januari 2026", &photos)
        .unwrap();
    let fetched = h
        .forum()
        .fetch_message(&post.id, &posted.message_id)
        .unwrap()
        .expect("posted message exists");

    let bytes = h
        .forum()
        .download_attachment(&fetched.attachments[0].url)
        .unwrap();

    assert_eq!(bytes, Some(photos[0].bytes.clone()));
}

fn editing_a_message_changes_its_label_and_keeps_its_photos(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Apotek Edit"), "Apotek Edit")
        .unwrap();
    let posted = h
        .forum()
        .post_message(
            &post.id,
            "17 Desember 2026",
            &[photo("IMG_0005.jpg", "red-8x6.jpg")],
        )
        .unwrap();
    let label = "17 Desember 2026\nPenanggung jawab: Budi\nKurir: BSA";

    let edited = h
        .forum()
        .edit_message(&post.id, &posted.message_id, label)
        .unwrap()
        .expect("posted message exists");

    assert_eq!(edited.id, posted.message_id);
    assert_eq!(edited.label, label);
    let fetched = h
        .forum()
        .fetch_message(&post.id, &posted.message_id)
        .unwrap()
        .expect("posted message exists");
    assert_eq!(fetched.label, label);
    let attachments: Vec<_> = fetched.attachments.iter().map(|a| a.id.clone()).collect();
    assert_eq!(attachments, posted.attachment_ids);
}

fn editing_a_message_in_an_archived_customer_post_works(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Toko Edit"), "Toko Edit")
        .unwrap();
    let posted = h
        .forum()
        .post_message(
            &post.id,
            "1 Januari 2026",
            &[photo("IMG_0006.jpg", "blue-8x6.jpg")],
        )
        .unwrap();
    h.archive(&post.id);

    let label = "1 Januari 2026\nKurir: BSA";
    h.forum()
        .edit_message(&post.id, &posted.message_id, label)
        .unwrap()
        .expect("posted message exists");

    let fetched = h
        .forum()
        .fetch_message(&post.id, &posted.message_id)
        .unwrap()
        .expect("posted message exists");
    assert_eq!(fetched.label, label);
}

fn editing_an_unknown_message_is_none(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Klinik Edit"), "Klinik Edit")
        .unwrap();
    let missing = MessageId("1000000000000000000".to_owned());
    assert_eq!(
        h.forum()
            .edit_message(&post.id, &missing, "1 Januari 2026")
            .unwrap(),
        None
    );
}

fn unknown_message_fetches_as_none(h: &dyn Harness) {
    let post = h
        .forum()
        .create_customer_post(&h.title("Klinik Pratama"), "Klinik Pratama")
        .unwrap();
    // A well-formed snowflake that no message has.
    let missing = MessageId("1000000000000000000".to_owned());
    assert_eq!(h.forum().fetch_message(&post.id, &missing).unwrap(), None);
}

fn unknown_customer_post_is_not_found(h: &dyn Harness) {
    let missing = CustomerPostId("1000000000000000001".to_owned());
    let result =
        h.forum()
            .post_message(&missing, "1 Januari 2026", &[photo("x.jpg", "red-8x6.jpg")]);
    assert_eq!(result, Err(ProofForumError::NotFound));
}

fn customer_post_url_opens_the_post_in_discord(h: &dyn Harness) {
    // Built from ids alone: no Discord call, so nothing is created.
    let post = CustomerPostId("1000000000000000002".to_owned());
    assert_eq!(
        h.forum().customer_post_url(&post),
        format!(
            "https://discord.com/channels/{}/1000000000000000002",
            h.server_id()
        )
    );
}

macro_rules! contract {
    ($($name:ident),* $(,)?) => {
        mod fake {
            $(
                #[test]
                fn $name() {
                    super::$name(&super::FakeHarness(super::FakeProofForum::new()));
                }
            )*
        }
        mod live {
            $(
                #[test]
                fn $name() {
                    let Some(harness) = super::LiveHarness::from_env() else { return };
                    let _turn = super::ONE_LIVE_TEST_AT_A_TIME
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    super::$name(&harness);
                }
            )*
        }
    };
}

contract!(
    created_customer_post_is_listed_with_its_exact_title,
    archived_customer_posts_are_listed,
    message_carries_its_label_and_photos_in_order,
    posting_into_an_archived_customer_post_works,
    a_fetched_attachment_downloads_to_the_photo_that_was_posted,
    editing_a_message_changes_its_label_and_keeps_its_photos,
    editing_a_message_in_an_archived_customer_post_works,
    editing_an_unknown_message_is_none,
    unknown_message_fetches_as_none,
    unknown_customer_post_is_not_found,
    customer_post_url_opens_the_post_in_discord,
);

/// Real Discord only: a post retried after a lost answer carries the same
/// nonce, and Discord (`enforce_nonce`) answers it with the message it already
/// has instead of posting it again.
#[test]
fn live_a_resent_message_is_posted_once() {
    let Some(h) = LiveHarness::from_env() else {
        return;
    };
    let _turn = ONE_LIVE_TEST_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let post = h
        .forum()
        .create_customer_post(&h.title("Apotek Retry"), "Apotek Retry")
        .unwrap();
    let photos = [photo("IMG_0004.jpg", "red-8x6.jpg")];

    let first = h
        .forum()
        .post_message(&post.id, "2 Januari 2026", &photos)
        .unwrap();
    let resent = h
        .forum()
        .post_message(&post.id, "2 Januari 2026", &photos)
        .unwrap();

    assert_eq!(resent, first);
}
