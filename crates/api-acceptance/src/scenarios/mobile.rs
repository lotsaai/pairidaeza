//! The journeys of `app/mobile.test.tsx`.

use protocol::MessageBlock;
use reqwest::Method;
use serde_json::json;

use super::{Scenario, notion, open_chat, phone_settings};
use crate::{
  Result,
  journeys::{
    Opened, Session, bot_reply, create_routine, delete_routine, no_such, open_routines, refused_routine_save, routine, routine_history,
    run_end, run_routine, save_routine, send_message,
  },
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
    run: |api| Box::pin(phone_settings(api)),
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
  Scenario {
    name: "mobile-routines",
    seeded: true,
    run: |api| Box::pin(routines(api)),
  },
  Scenario {
    name: "mobile-routine-limit",
    seeded: true,
    run: |api| Box::pin(routine_limit(api)),
  },
];

/// On the phone: creates a routine of "Pocket routines" (daily at 09:00, active), moves it to weekdays, pauses it and runs it now; its
/// history reads again as the run is queued, replies and ends. The run's message opens in the chat, then the bot's details open
/// again, read the routines and the routine's history, and the routine is deleted.
async fn routines(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let mut opened = session.open_chat(api, "Pocket routines").await?;
  let bot = session.bot("Pocket routines")?.id.clone();
  open_routines(api, &bot).await?;
  let created = create_routine(
    api,
    &bot,
    "Pocket digest",
    "Write a one-line greeting for the week ahead.",
    "0 9 * * *",
  )
  .await?;
  routine_history(api, &created.id).await?;
  let weekdays = save_routine(api, &created, |r| r.crons = vec!["0 9 * * 1-5".to_owned()]).await?;
  save_routine(api, &weekdays, |r| r.active = false).await?;
  run_routine(api, &created.id).await?;
  routine_history(api, &created.id).await?;
  bot_reply(api, &mut opened.events).await?;
  routine_history(api, &created.id).await?;
  run_end(api, &mut opened.events).await?;
  routine_history(api, &created.id).await?;
  open_routines(api, &bot).await?;
  routine_history(api, &created.id).await?;
  delete_routine(api, &created.id).await
}

/// On the phone: opens "Overflow digest" of "Pocket crowd", which already has as many active routines as a bot may, and turns it on;
/// the API refuses, in words the app shows.
async fn routine_limit(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  session.open_chat(api, "Pocket crowd").await?;
  let bot = session.bot("Pocket crowd")?.id.clone();
  let routines = open_routines(api, &bot).await?;
  let overflow = routine(&routines, "Overflow digest")?;
  routine_history(api, &overflow.id).await?;
  refused_routine_save(api, overflow, 422, |r| r.active = true).await
}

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

/// The same in a bot made on the phone: a message of its own to act on, sent once its introduction landed and acted on once its reply
/// did.
async fn fresh_actions(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (bot, mut opened) = session.create_bot(api, "Pocket quoter").await?;
  bot_reply(api, &mut opened.events).await?;
  let sent = send_message(api, &bot.id, "what does tomorrow look like?", None).await?;
  bot_reply(api, &mut opened.events).await?;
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
