//! The journeys of `app/src/lib/async-ui.test.tsx` (app/testing/gated-app.tsx: the app, with answers a test holds).

use protocol::MessageBlock;
use serde_json::json;

use super::{Scenario, mobile::answer};
use crate::{
  Result,
  journeys::{Session, bot_reply, no_such, send_message},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "async-rename",
    seeded: true,
    run: |api| Box::pin(rename(api)),
  },
  Scenario {
    name: "async-pin",
    seeded: true,
    run: |api| Box::pin(pin(api, "Pin here", true)),
  },
  Scenario {
    name: "async-create-bot",
    seeded: true,
    run: |api| Box::pin(create_bot(api)),
  },
  Scenario {
    name: "async-delete-bot",
    seeded: true,
    run: |api| Box::pin(delete_bot(api)),
  },
  Scenario {
    name: "async-answer",
    seeded: true,
    run: |api| Box::pin(apply_answer(api)),
  },
  Scenario {
    name: "async-sending",
    seeded: true,
    run: |api| Box::pin(sending(api)),
  },
  Scenario {
    name: "async-logout-pin",
    seeded: true,
    run: |api| Box::pin(pin(api, "Logout pin", false)),
  },
];

/// " Pro" typed after the bot's name: the first key's save is held, the rest ride a second one; a fresh session lists the new name.
async fn rename(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Renamed").await?;
  let id = session.bot("Renamed")?.id.clone();
  session.edit_bot(api, &id, |d| "Renamed ".clone_into(&mut d.name)).await?;
  session.edit_bot(api, &id, |d| "Renamed Pro".clone_into(&mut d.name)).await?;
  Session::open(api).await.map(drop)
}

/// Pins `title`; with `fresh`, a new session lists it under Pinned.
async fn pin(api: &mut Api, title: &str, fresh: bool) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.set_chat(api, title, json!({ "pinned": true })).await?;
  if fresh {
    Session::open(api).await?;
  }
  Ok(())
}

async fn create_bot(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_bot(api, "Gated analyst").await.map(drop)
}

/// Deletes "Dimmed"; a fresh session lists it no more.
async fn delete_bot(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.delete_bot(api, "Dimmed").await?;
  Session::open(api).await.map(drop)
}

/// Applies the card's proposed instructions: the answer, then the bot's new instructions.
async fn apply_answer(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let opened = session.open_chat(api, "Card holder").await?;
  let after = opened
    .page
    .messages
    .iter()
    .flat_map(|m| &m.blocks)
    .find_map(|b| match b {
      MessageBlock::Ask(ask) => ask.instruction_update.as_ref().map(|u| u.after.clone()),
      _ => None,
    })
    .ok_or_else(|| no_such("instruction update in", "Card holder"))?;
  answer(api, &opened, "Apply").await?;
  let id = session.bot("Card holder")?.id.clone();
  session.edit_bot(api, &id, |d| d.instructions = after).await
}

/// Sends a message; its reply arrives once the send is answered.
async fn sending(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let mut opened = session.open_chat(api, "Listener").await?;
  send_message(api, &session.chat("Listener")?.id, "draft the release note", None).await?;
  bot_reply(api, &mut opened.events).await
}
