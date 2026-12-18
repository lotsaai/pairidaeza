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
  Scenario {
    name: "transcript-send-steady",
    seeded: true,
    run: |api| Box::pin(send_steady(api)),
  },
];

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

async fn divider(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let chat = session.chat("Dated")?.id.clone();
  session.open_chat(api, "Dated").await?;
  for words in ["first line", "second line"] {
    send_message(api, &chat, words, None).await?;
  }
  Ok(())
}

async fn reaction(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let chat = session.chat("Reaction keeper")?.id.clone();
  let opened = session.open_chat(api, "Reaction keeper").await?;
  let quoted = opened.message("which launch date did we pick?")?;
  send_message(api, &chat, "🎉", Some(&quoted)).await?;
  Session::open(api).await?.open_chat(api, "Reaction keeper").await.map(drop)
}

async fn send_steady(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  session.open_chat(api, "Researcher").await?;
  session.open_chat(api, "Launch team").await.map(drop)
}
