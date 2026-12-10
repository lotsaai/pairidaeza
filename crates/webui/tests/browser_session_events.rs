//! A browser session follows a chat's events through the browser server as they happen: the reply to a sent message arrives on the
//! stream while it is still open. `test:web` runs it after `real_provider_web_session`, against the run's browser server and the
//! seed's `Streamed` bot (`.mise/lib/seed-test-api.sql`), whose replies come from the test model.

use std::{str, time::Duration};

use reqwest::header::{COOKIE, ORIGIN};
use serde::Deserialize;
use serde_json::json;
use url::Url;
use uuid::Uuid;

/// The `Streamed` bot's chat.
const CHAT: &str = "019b0a00-0000-7000-8000-000000000125";

/// The part of a transcript page this check reads.
#[derive(Deserialize)]
struct Page {
  /// The chat's newest event cursor.
  cursor: i64,
}

#[tokio::test]
#[ignore = "requires the run's browser server, a signed-in browser session and the test model"]
async fn a_reply_streams_through_the_browser_server() {
  let origin: Url = std::env::var("PAIRIDAEZA_WEB_ORIGIN")
    .expect("PAIRIDAEZA_WEB_ORIGIN must be set")
    .parse()
    .expect("PAIRIDAEZA_WEB_ORIGIN must be a URL");
  let session = std::env::var("PAIRIDAEZA_TEST_WEB_SESSION").expect("PAIRIDAEZA_TEST_WEB_SESSION must be set");
  rustls::crypto::aws_lc_rs::default_provider()
    .install_default()
    .expect("install rustls crypto provider");
  let cookie = format!("id={session}");
  let http = reqwest::Client::new();
  let messages = origin.join(&format!("/api/v1/chats/{CHAT}/messages")).expect("messages URL");
  let page: Page = http
    .get(format!("{messages}?limit=1"))
    .header(COOKIE, &cookie)
    .send()
    .await
    .expect("read the chat")
    .error_for_status()
    .expect("the chat's page was refused")
    .json()
    .await
    .expect("decode the chat's page");
  let mut events = http
    .get(
      origin
        .join(&format!("/api/v1/chats/{CHAT}/events?after={}", page.cursor))
        .expect("events URL"),
    )
    .header(COOKIE, &cookie)
    .send()
    .await
    .expect("follow the chat's events")
    .error_for_status()
    .expect("following the chat's events was refused");
  http
    .post(messages)
    .header(COOKIE, &cookie)
    .header(ORIGIN, origin.origin().ascii_serialization())
    .header("x-pairidaeza-request", "1")
    .json(&json!({ "id": Uuid::now_v7(), "blocks": [{ "kind": "text", "text": "Say hello in one short sentence." }] }))
    .send()
    .await
    .expect("send a message")
    .error_for_status()
    .expect("the message was refused");
  let heard = tokio::time::timeout(Duration::from_secs(60), async {
    let mut heard = String::new();
    while !heard.contains(r#""role":"bot""#) {
      let chunk = events
        .chunk()
        .await
        .expect("read the chat's events")
        .expect("the stream ended before the reply");
      heard.push_str(str::from_utf8(&chunk).expect("events are UTF-8"));
    }
    heard
  })
  .await
  .expect("no reply arrived on the open stream within a minute");
  assert!(heard.contains(r#""type":"message""#), "{heard}");
}
