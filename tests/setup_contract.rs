//! Live contract for the first-run Discord setup operations.
//!
//! The test-only bot and server are supplied through the same environment as
//! the upload contract. Without them, the suite skips cleanly.

use warehouse_delivery_proof::proof_forum::bot_invite_url;
use warehouse_delivery_proof::proof_forum::discord::DiscordProofForum;
use warehouse_delivery_proof::proof_forum::{ProofForumError, SetupForum};

fn live() -> Option<(DiscordProofForum, String, String)> {
    let token = std::env::var("BUKTI_KIRIM_TEST_DISCORD_TOKEN").ok()?;
    let server = std::env::var("BUKTI_KIRIM_TEST_SERVER_ID").ok()?;
    let forum = std::env::var("BUKTI_KIRIM_TEST_PROOF_FORUM_ID").ok()?;
    Some((
        DiscordProofForum::new(&token, &server, &forum),
        server,
        forum,
    ))
}

#[test]
fn setup_discovers_the_test_server_and_proof_forum_with_required_permissions() {
    let Some((setup, server_id, forum_id)) = live() else {
        eprintln!("skipping live setup contract: Discord test variables are not set");
        return;
    };
    let identity = setup.bot_identity().unwrap();
    assert!(!identity.application_id.is_empty());
    assert_eq!(identity.application_id, identity.user_id);

    let servers = setup.list_servers().unwrap();
    assert!(
        servers.iter().any(|server| server.id == server_id),
        "{servers:?}"
    );

    let categories = setup.list_categories(&server_id).unwrap();
    assert!(!categories.is_empty(), "the test server needs a category");
    let forums = setup.list_proof_forums(&server_id, None).unwrap();
    assert!(
        forums.iter().any(|forum| forum.id == forum_id),
        "{forums:?}"
    );

    let permission = setup.check_permissions(&server_id, &forum_id).unwrap();
    assert!(
        permission.sufficient(),
        "missing permissions: {:?}",
        permission.missing
    );

    let invite = bot_invite_url(&identity.application_id);
    assert!(invite.contains(&format!("client_id={}", identity.application_id)));
    assert!(invite.contains("scope=bot"));
    assert!(invite.contains("permissions=309237746688"));
}

#[test]
fn setup_rejects_a_wrong_token_as_unauthorized() {
    let Ok(token) = std::env::var("BUKTI_KIRIM_TEST_DISCORD_TOKEN") else {
        eprintln!("skipping live setup contract: Discord test variables are not set");
        return;
    };
    // Keep the real token's shape (bot id, timestamp) but break its signature,
    // the way a mistyped paste would. The wizard checks a pasted token the
    // same way: `bot_identity` on a forum with no server or Proof Forum yet.
    let (head, _signature) = token.rsplit_once('.').expect("a bot token has three parts");
    let wrong = format!("{head}.this-signature-is-wrong-xxxxxxxxxxxxxxxxx");
    let setup = DiscordProofForum::new(&wrong, "", "");

    assert_eq!(setup.bot_identity(), Err(ProofForumError::Unauthorized));
}
