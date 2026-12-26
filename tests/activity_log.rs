//! The maintainer's log file, installed as the process's logger (so this file
//! holds one test: a test binary is one process). An upload pass, a failing
//! pass and a rejected token through the real Discord adapter, with recorded
//! responses, must land in the log in English, without the bot token.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use jiff::civil::date;
use warehouse_delivery_proof::activity_log;
use warehouse_delivery_proof::clock::FixedClock;
use warehouse_delivery_proof::proof_forum::discord::{
    DiscordProofForum, HttpRequest, HttpResponse, Transport,
};
use warehouse_delivery_proof::proof_forum::fake::FakeProofForum;
use warehouse_delivery_proof::proof_forum::{ProofForum, ProofForumError};
use warehouse_delivery_proof::upload_engine::UploadEngine;

const TOKEN: &str = "MTIzNDU2Nzg5MDEyMzQ1Njc4.GabcDE.not-a-real-token-but-shaped-like-one";

/// Answers every request with HTTP 401, as Discord does for a wrong token.
struct RejectsToken(Mutex<Vec<String>>);

impl Transport for RejectsToken {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let auth = request
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("authorization"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        self.0.lock().unwrap().push(auth);
        Ok(HttpResponse {
            status: 401,
            headers: vec![("content-type".into(), "application/json".into())],
            body: br#"{"message": "401: Unauthorized", "code": 0}"#.to_vec(),
        })
    }
}

fn put(proof_folder: &Path, relative: &str) {
    let path = proof_folder.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/red-8x6.jpg"),
        path,
    )
    .unwrap();
}

#[test]
fn passes_uploads_and_errors_are_logged_in_english_without_the_token() {
    let data_folder = tempfile::tempdir().unwrap();
    let proof_folder = tempfile::tempdir().unwrap();
    let log_path = data_folder.path().join("warehouse-delivery-proof.log");
    activity_log::install(&log_path, activity_log::MAX_BYTES).unwrap();
    activity_log::redact(TOKEN);
    put(
        proof_folder.path(),
        "Puskesmas Ubung/2026-12-17/IMG_0001.jpg",
    );
    let engine = |forum: Arc<dyn ProofForum>| {
        UploadEngine::new(
            proof_folder.path(),
            forum,
            data_folder.path().join("warehouse-delivery-proof.sqlite3"),
            Arc::new(FixedClock(date(2026, 12, 18))),
        )
    };

    // A pass that uploads.
    let fake = Arc::new(FakeProofForum::new());
    engine(fake.clone()).upload_pass().unwrap();
    // A pass that stops on a transient error.
    put(
        proof_folder.path(),
        "Puskesmas Ubung/2026-12-18/IMG_0002.png",
    );
    fake.fail_next_post_message(ProofForumError::Unavailable("connection reset".into()));
    engine(fake.clone()).upload_pass().unwrap_err();
    // A pass through the real adapter with a rejected token.
    let transport = Arc::new(RejectsToken(Mutex::new(Vec::new())));
    let discord = DiscordProofForum::new(TOKEN, "1300000000000000000", "1300000000000000009")
        .with_transport(transport.clone())
        .with_sleep(Arc::new(|_| {}));
    // A fresh folder and ledger have no Customer identity or upload history.
    let other_proof_folder = tempfile::tempdir().unwrap();
    put(
        other_proof_folder.path(),
        "Puskesmas Ubung/2026-12-17/IMG_0001.jpg",
    );
    UploadEngine::new(
        other_proof_folder.path(),
        Arc::new(discord),
        data_folder.path().join("other-ledger.json"),
        Arc::new(FixedClock(date(2026, 12, 18))),
    )
    .upload_pass()
    .unwrap_err();
    // Even a careless log line with the token in it.
    log::error!("request failed with Authorization: Bot {TOKEN}");
    log::logger().flush();

    assert_eq!(transport.0.lock().unwrap()[0], format!("Bot {TOKEN}"));
    let log = fs::read_to_string(&log_path).unwrap();
    for expected in [
        "upload pass started",
        "uploaded 1 photo of \"Puskesmas Ubung\" 2026-12-17 as message",
        "upload pass finished: 1 photo from 1 delivery",
        "upload pass stopped: upload-error-discord-unavailable (detail=connection reset)",
        "Discord answered HTTP 401 on GET",
        "upload pass stopped: upload-error-unauthorized",
        "Authorization: Bot [redacted]",
    ] {
        assert!(log.contains(expected), "{expected:?} missing from:\n{log}");
    }
    assert!(
        !log.contains(TOKEN),
        "the token leaked into the log:\n{log}"
    );
}
