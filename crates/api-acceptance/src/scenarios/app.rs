//! The journeys of `app/App.test.tsx`.

use serde_json::Value;

use super::{Scenario, general_lists, notion, open_chat, open_only, phone_settings};
use crate::{
  Result,
  journeys::{
    Session, bot_reply, create_routine, delete_routine, open_routines, routine, routine_history, run_end, run_routine, save_routine,
    send_message,
  },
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
    run: |api| Box::pin(settings_dialog(api)),
  },
  Scenario {
    name: "app-phone-settings",
    seeded: true,
    run: |api| Box::pin(phone_settings(api)),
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

/// The bot whose routine `routine_lifecycle` creates, changes and deletes.
const KEEPER: &str = "Routine keeper";

/// The bot whose seeded routine `routine_run` runs.
const RUNNER: &str = "Routine runner";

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

/// Creates a bot and waits for its introduction, sends it `words` and waits for the reply, then answers that message with `text`.
async fn fresh_answer(api: &mut Api, name: &str, words: &str, text: &str) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (bot, mut opened) = session.create_bot(api, name).await?;
  bot_reply(api, &mut opened.events).await?;
  let sent = send_message(api, &bot.id, words, None).await?;
  bot_reply(api, &mut opened.events).await?;
  send_message(api, &bot.id, text, Some(&sent)).await.map(drop)
}

/// A new bot introduces itself in its chat.
async fn recruiter(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (_, mut opened) = session.create_bot(api, "Recruiter").await?;
  bot_reply(api, &mut opened.events).await
}

/// Opens the keeper's Routines tab, creates a routine (daily at 09:00, active), opens it, moves it to weekdays, pauses it and deletes
/// it, as the bot panel does.
async fn routine_lifecycle(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  session.open_chat(api, KEEPER).await?;
  let bot = session.bot(KEEPER)?.id.clone();
  open_routines(api, &bot).await?;
  let created = create_routine(api, &bot, "Weekly review", "Sum up what this chat decided this week.", "0 9 * * *").await?;
  routine_history(api, &created.id).await?;
  let weekdays = save_routine(api, &created, |r| r.crons = vec!["0 9 * * 1-5".to_owned()]).await?;
  save_routine(api, &weekdays, |r| r.active = false).await?;
  delete_routine(api, &created.id).await
}

/// Opens the runner's seeded "Morning digest" and runs it now: its history reads again after the run is queued, when its reply
/// arrives, and when the run ends.
async fn routine_run(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let mut opened = session.open_chat(api, RUNNER).await?;
  let bot = session.bot(RUNNER)?.id.clone();
  let routines = open_routines(api, &bot).await?;
  let digest = routine(&routines, "Morning digest")?.id.clone();
  routine_history(api, &digest).await?;
  run_routine(api, &digest).await?;
  routine_history(api, &digest).await?;
  bot_reply(api, &mut opened.events).await?;
  routine_history(api, &digest).await?;
  run_end(api, &mut opened.events).await?;
  routine_history(api, &digest).await.map(drop)
}

async fn integrations_count(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  notion(&mut session, api, true).await
}

/// Makes a bot from a template and waits for its introduction, so no run of it is left working for the journeys after it.
async fn template(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let (_, mut opened) = session.create_bot_from_template(api, "Claude Proxy").await?;
  bot_reply(api, &mut opened.events).await
}

/// Opens Settings at General, then Usage.
async fn settings_dialog(api: &mut Api) -> Result<()> {
  Session::open(api).await?;
  general_lists(api).await?;
  api.get::<Value>("/api/v1/me/usage?range=30d").await.map(drop)
}
