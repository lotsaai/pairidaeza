//! The journeys of `app/src/features/conversations/transcript.test.tsx`.

use protocol::MessagePage;
use serde_json::Value;

use super::Scenario;
use crate::{
  Result,
  journeys::{Session, send_message},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "transcript-older-pages",
    seeded: true,
    run: |api| Box::pin(older_pages(api)),
  },
  Scenario {
    name: "transcript-divider",
    seeded: true,
    run: |api| Box::pin(divider(api)),
  },
  Scenario {
    name: "transcript-reaction",
    seeded: true,
    run: |api| Box::pin(reaction(api)),
  },
];

/// One device fills "Long history" with 120 notes (app/testing/transcript-app.tsx); another opens it and scrolls up through two older
/// pages, each read from the cursor the page before it gave.
async fn older_pages(api: &mut Api) -> Result<()> {
  let seeder = Session::open(api).await?;
  let chat = seeder.chat("Long history")?.id.clone();
  for n in 1..=120 {
    send_message(api, &chat, &format!("Note {n:03}"), None).await?;
  }
  api.get::<Value>(&format!("/api/v1/chats/{chat}/messages?limit=1")).await?;
  let reader = Session::open(api).await?;
  let mut page = reader.open_chat(api, "Long history").await?.page;
  for _ in 0..2 {
    let Some(before) = page.next_cursor else { break };
    page = api
      .get::<MessagePage>(&format!("/api/v1/chats/{chat}/messages?limit=50&before={before}"))
      .await?;
  }
  Ok(())
}

/// Two messages sent one after the other.
async fn divider(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let chat = session.chat("Dated")?.id.clone();
  session.open_chat(api, "Dated").await?;
  for words in ["first line", "second line"] {
    send_message(api, &chat, words, None).await?;
  }
  Ok(())
}

/// A reaction to a seeded message, then a fresh session opens the chat.
async fn reaction(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let chat = session.chat("Reaction keeper")?.id.clone();
  let opened = session.open_chat(api, "Reaction keeper").await?;
  let quoted = opened.message("which launch date did we pick?")?;
  send_message(api, &chat, "🎉", Some(&quoted)).await?;
  Session::open(api).await?.open_chat(api, "Reaction keeper").await.map(drop)
}
