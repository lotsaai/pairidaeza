//! The journeys of `app/mobile.test.tsx`.

use protocol::MessageBlock;
use reqwest::Method;
use serde_json::json;

use super::{Scenario, notion, open_chat, open_only};
use crate::{
  Result,
  journeys::{Opened, Session, bot_reply, no_such, send_message},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "mobile-relay",
    seeded: true,
    run: |api| Box::pin(relay(api)),
  },
  Scenario {
    name: "mobile-approval",
    seeded: true,
    run: |api| Box::pin(approval(api)),
  },
  Scenario {
    name: "mobile-actions",
    seeded: true,
    run: |api| Box::pin(actions(api)),
  },
  Scenario {
    name: "mobile-fresh-actions",
    seeded: true,
    run: |api| Box::pin(fresh_actions(api)),
  },
  Scenario {
    name: "mobile-bot-creation",
    seeded: true,
    run: |api| Box::pin(bot_creation(api)),
  },
  Scenario {
    name: "mobile-settings",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "mobile-bot-details",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Writer")),
  },
  Scenario {
    name: "mobile-search",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Finance")),
  },
  Scenario {
    name: "mobile-integrations",
    seeded: true,
    run: |api| Box::pin(integrations(api)),
  },
];

/// Sends a message, its reply arrives, then the chat is opened again from the list.
async fn relay(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let mut opened = session.open_chat(api, "Pocket relay").await?;
  send_message(api, &session.chat("Pocket relay")?.id, "Shorten the summary", None).await?;
  bot_reply(api, &mut opened.events).await?;
  session.open_chat(api, "Pocket relay").await.map(drop)
}

/// Answers the question's "Allow once".
async fn approval(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let opened = session.open_chat(api, "Pocket approver").await?;
  answer(api, &opened, "Allow once").await
}

/// Answers the question on the page that offers `label` with that action (`answerAsk`).
pub(super) async fn answer(api: &mut Api, opened: &Opened, label: &str) -> Result<()> {
  let (message, action) = opened
    .page
    .messages
    .iter()
    .find_map(|m| {
      m.blocks.iter().find_map(|b| match b {
        MessageBlock::Ask(ask) => ask.actions.iter().find(|a| a.label == label).map(|a| (m, a.id.clone())),
        _ => None,
      })
    })
    .ok_or_else(|| no_such("question action", label))?;
  let path = format!("/api/v1/chats/{}/messages/{}/answer", message.thread_id, message.id);
  api.write(Method::POST, &path, Some(&json!({ "actionId": action }))).await.map(drop)
}

/// Reacts to a seeded message, replies to it, then opens the chat again from the list.
async fn actions(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let chat = session.chat("Pocket actions")?.id.clone();
  let opened = session.open_chat(api, "Pocket actions").await?;
  let quoted = opened.message("is the hiring loop on track?")?;
  send_message(api, &chat, "👍", Some(&quoted)).await?;
  send_message(api, &chat, "move it to Friday", Some(&quoted)).await?;
  session.open_chat_id(api, &chat).await.map(drop)
}

/// The same in a bot made on the phone: a message of its own to act on.
async fn fresh_actions(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (bot, _) = session.create_bot(api, "Pocket quoter").await?;
  let sent = send_message(api, &bot.id, "what does tomorrow look like?", None).await?;
  send_message(api, &bot.id, "👍", Some(&sent)).await?;
  send_message(api, &bot.id, "move it to Friday", Some(&sent)).await?;
  session.open_chat_id(api, &bot.id).await.map(drop)
}

/// A bot made on the phone is there in a fresh session.
async fn bot_creation(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (bot, _) = session.create_bot(api, "Pocket scout").await?;
  Session::open(api).await?.open_chat_id(api, &bot.id).await.map(drop)
}

/// Installs and removes Notion, then makes a bot from a template.
async fn integrations(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  notion(&mut session, api, true).await?;
  session.create_bot_from_template(api, "Claude Proxy").await.map(drop)
}
