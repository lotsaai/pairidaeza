//! The journeys of `app/src/features/bots/bots.test.tsx`.

use super::{Scenario, open_only};
use crate::{
  Result,
  journeys::{Session, keystrokes},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "bots-durable",
    seeded: true,
    run: |api| Box::pin(durable(api)),
  },
  Scenario {
    name: "bots-conflict",
    seeded: true,
    run: |api| Box::pin(conflict(api)),
  },
  Scenario {
    name: "bots-instructions",
    seeded: true,
    run: |api| Box::pin(instructions(api)),
  },
  Scenario {
    name: "bots-default-no-delete",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
];

/// A created bot is there in a fresh session.
async fn durable(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_bot(api, "Durable").await?;
  Session::open(api).await.map(drop)
}

/// Types `text` into the instructions of the bot `name` while the first key's save is held: that save, then one with the whole text.
async fn type_instructions(session: &mut Session, api: &mut Api, name: &str, text: &str) -> Result<()> {
  let id = session.bot(name)?.id.clone();
  for typed in keystrokes(text).take(1).chain([text]) {
    session.edit_bot(api, &id, |d| typed.clone_into(&mut d.instructions)).await?;
  }
  Ok(())
}

/// One device saves the bot's instructions; another, loaded before, saves its own edit under the old revision and is refused.
async fn conflict(api: &mut Api) -> Result<()> {
  let mut other = Session::open(api).await?;
  other.open_chat(api, "Contested").await?;
  let mut stale = Session::open(api).await?;
  type_instructions(&mut other, api, "Contested", "Changed elsewhere").await?;
  stale.open_chat(api, "Contested").await?;
  let id = stale.bot("Contested")?.id.clone();
  stale.edit_stale_bot(api, &id, |d| " ".clone_into(&mut d.instructions)).await
}

/// Typed instructions are there in a fresh session.
async fn instructions(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Instructed").await?;
  type_instructions(&mut session, api, "Instructed", "Persist this instruction").await?;
  Session::open(api).await?.open_chat(api, "Instructed").await.map(drop)
}
