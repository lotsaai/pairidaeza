//! The journeys of `app/App.test.tsx`.

use serde_json::{Value, json};
use uuid::Uuid;

use super::{Scenario, notion, open_chat, open_only};
use crate::{
  Result,
  journeys::{Session, bot_reply, no_such, send_message},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "app-sender",
    seeded: true,
    run: |api| Box::pin(sender(api)),
  },
  Scenario {
    name: "app-option-question",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "app-quoted",
    seeded: true,
    run: |api| Box::pin(answer(api, "Quoted", "can the offsite move a day?", "move it to Friday")),
  },
  Scenario {
    name: "app-reacted",
    seeded: true,
    run: |api| Box::pin(answer(api, "Reacted", "did the board deck go out?", "🎉")),
  },
  Scenario {
    name: "app-fresh-quoter",
    seeded: true,
    run: |api| {
      Box::pin(fresh_answer(
        api,
        "Fresh quoter",
        "what does next week look like?",
        "move it to Friday",
      ))
    },
  },
  Scenario {
    name: "app-fresh-reactor",
    seeded: true,
    run: |api| Box::pin(fresh_answer(api, "Fresh reactor", "what does next month look like?", "🎉")),
  },
  Scenario {
    name: "app-recruiter",
    seeded: true,
    run: |api| Box::pin(recruiter(api)),
  },
  Scenario {
    name: "app-new-bot-name",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "app-search-opens",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Finance")),
  },
  Scenario {
    name: "app-routine-lifecycle",
    seeded: true,
    run: |api| Box::pin(routine_lifecycle(api)),
  },
  Scenario {
    name: "app-phone-bot-details",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Writer")),
  },
  Scenario {
    name: "app-settings-dialog",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "app-phone-settings",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "app-integrations-count",
    seeded: true,
    run: |api| Box::pin(integrations_count(api)),
  },
  Scenario {
    name: "app-template",
    seeded: true,
    run: |api| Box::pin(template(api)),
  },
  Scenario {
    name: "app-activity",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "app-routine-run",
    seeded: true,
    run: |api| Box::pin(routine_run(api)),
  },
];

/// The bot whose routines the routine journeys change.
const RESEARCHER: &str = "Researcher";

/// Sends a message, the bot replies on the open chat, and a fresh session opens the chat again.
async fn sender(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let mut opened = session.open_chat(api, "Sender").await?;
  send_message(api, &session.chat("Sender")?.id, "tighten the intro", None).await?;
  bot_reply(api, &mut opened.events).await?;
  open_chat(api, "Sender").await
}

/// Answers the seeded message `quoted` in the chat `title` with `text` (a reply, or a reaction when it is an emoji).
async fn answer(api: &mut Api, title: &str, quoted: &str, text: &str) -> Result<()> {
  let session = Session::open(api).await?;
  let opened = session.open_chat(api, title).await?;
  let quoted = opened.message(quoted)?;
  send_message(api, &session.chat(title)?.id, text, Some(&quoted)).await.map(drop)
}

/// Creates a bot, sends it `words`, then answers that message with `text`.
async fn fresh_answer(api: &mut Api, name: &str, words: &str, text: &str) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (bot, _) = session.create_bot(api, name).await?;
  let sent = send_message(api, &bot.id, words, None).await?;
  send_message(api, &bot.id, text, Some(&sent)).await.map(drop)
}

/// A new bot introduces itself in its chat.
async fn recruiter(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (_, mut opened) = session.create_bot(api, "Recruiter").await?;
  bot_reply(api, &mut opened.events).await
}

/// Adds a paused routine to the researcher (`addRoutine`), then deletes it (`removeRoutine`).
async fn routine_lifecycle(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, RESEARCHER).await?;
  let researcher = session.bot(RESEARCHER)?.id.clone();
  let before = session.list("workspace", "routines")?;
  let mut added = before.clone();
  added.push(json!({
    "id": Uuid::now_v7().to_string(),
    "botId": researcher,
    "name": "New routine",
    "instruction": "",
    "schedule": "Weekdays at 9:00 AM",
    "active": false,
    "runs": [],
  }));
  session.save_document(api, "workspace", json!({ "routines": added })).await?;
  session.save_document(api, "workspace", json!({ "routines": before })).await
}

/// Runs the researcher's "Weekly growth review" now (`runRoutine`): the run is logged first.
async fn routine_run(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, RESEARCHER).await?;
  let mut next = session.list("workspace", "routines")?;
  let routine = next
    .iter_mut()
    .find(|r| r.get("name").and_then(Value::as_str) == Some("Weekly growth review"))
    .ok_or_else(|| no_such("routine", "Weekly growth review"))?;
  let mut runs = vec![json!("Just now")];
  runs.extend(routine.get("runs").and_then(Value::as_array).cloned().unwrap_or_default());
  routine["runs"] = Value::Array(runs);
  session.save_document(api, "workspace", json!({ "routines": next })).await
}

async fn integrations_count(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  notion(&mut session, api, true).await
}

async fn template(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_bot_from_template(api, "Claude Proxy").await.map(drop)
}
