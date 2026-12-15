//! What the app does as a person uses it, as requests in the app's order: opening the workspace and chats, sending, creating and
//! editing bots, chats and routines, and saving the fixture documents. Each body is built the way the app builds it.

use std::{
  collections::{BTreeMap, BTreeSet},
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use protocol::{
  AccountModels, AskStatus, BotDefinition, Chat, ChatEventKind, ComputerSetup, CreateBot, CreateGroup, CreateRoutine, CreateSection,
  MessageBlock, MessagePage, MessageRole, Organization, Routine, RoutineRun, RunActivity, RunRoutine, RunState, SaveBot, SaveRoutine,
  Section, SendMessage, StoredBot, TextBlock, UserDeviceList,
};
use reqwest::Method;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
  Error, Result,
  recorder::{Api, Stream},
};

/// How long a bot's reply from the test model may take.
const REPLY_WITHIN: Duration = Duration::from_secs(60);

/// The bot colors in the app's order (`botColors`, app/src/features/bots/state.ts): the New bot form starts with the first, a template
/// takes the one of its place in the catalog.
const BOT_COLORS: [&str; 7] = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];
const NEW_BOT_COLOR: &str = "#3EC5A8";

/// The time zone the routine tests give the app (`localeSettings` in `app/App.test.tsx` and `app/mobile.test.tsx`): the zone a new
/// routine's schedule is read in. The seeded routines have it too (`seed_routine`, .mise/lib/test-api.sh).
pub(crate) const ROUTINE_TIME_ZONE: &str = "Europe/Berlin";

/// How many runs the first page of a routine's history holds as the app reads it (`ROUTINE_RUNS_FIRST_PAGE`,
/// app/src/features/bots/state.ts).
const ROUTINE_RUNS_FIRST_PAGE: u32 = 5;

/// A fixture document as the API answers a save of it.
#[derive(Debug, Deserialize)]
struct Document {
  revision: u64,
  state: Value,
}

/// A chat the app has open: the page it read and its events.
#[derive(Debug)]
pub(crate) struct Opened {
  pub(crate) page: MessagePage,
  pub(crate) events: Stream,
}

impl Opened {
  /// The id of the message on the page that says `text`.
  pub(crate) fn message(&self, text: &str) -> Result<String> {
    self
      .page
      .messages
      .iter()
      .find(|m| m.blocks.iter().any(|b| b.spoken() == Some(text)))
      .map(|m| m.id.clone())
      .ok_or_else(|| no_such("message", text))
  }
}

/// What one app session knows: the lists the workspace load read, the revisions of what it saved since.
#[derive(Debug, Default)]
pub(crate) struct Session {
  pub(crate) chats: Vec<Chat>,
  pub(crate) sections: Vec<Section>,
  pub(crate) bots: Vec<StoredBot>,
  /// The space the app works in: the personal organization's default space.
  pub(crate) space: String,
  /// The personal organization.
  pub(crate) org: String,
  /// The account's model connections and roles as the Models store read them.
  pub(crate) account: AccountModels,
  /// Each fixture document's revision and state, by name.
  documents: BTreeMap<String, (u64, Value)>,
}

impl Session {
  /// What the app reads as it opens, in its order, then the chat a wide window shows first (the first listed: not archived, not
  /// snoozed). A phone shows the list instead and reads no chat; recording it anyway answers either layout. The chat list reads the
  /// space's runs and follows their changes while it shows (`useSpaceRuns`).
  pub(crate) async fn open(api: &mut Api) -> Result<Self> {
    let mut session = Self::bootstrap(api).await?;
    let orgs: Vec<Organization> = api.get("/api/v1/orgs").await?;
    api.get::<Value>("/api/v1/orgs").await?;
    session.chats = api.get("/api/v1/chats").await?;
    session.sections = api.get("/api/v1/sections").await?;
    session.bots = api.get("/api/v1/bots").await?;
    let personal = orgs
      .iter()
      .find(|o| o.is_personal)
      .ok_or_else(|| no_such("personal organization", ""))?;
    let space = personal
      .spaces
      .iter()
      .find(|s| s.is_default)
      .ok_or_else(|| no_such("default space", &personal.name))?;
    session.space = space.id.clone();
    session.org = personal.id.clone();
    session.account = session.models(api).await?;
    // A bot's model row and the message box's model read the space's policy for the model it locks (`useSpaceModelLock`); recorded
    // here so any later view of them has its answer.
    api.get::<Value>(&format!("/api/v1/spaces/{}/policy", session.space)).await?;
    // The Approvals store reads the account's approval mode as the app opens (`loadApprovals`); the Models page shows it.
    api.get::<Value>("/api/v1/me/approvals/mode").await?;
    // The Computers settings section is offered by what these say (`loadComputer`), so the app reads them as it opens.
    api.get::<ComputerSetup>("/api/v1/me/computers").await?;
    api.get::<UserDeviceList>("/api/v1/me/devices").await?;
    session.runs(api).await?;
    api.follow(&format!("/api/v1/spaces/{}/activity/events", session.space)).await?;
    let now = now_ms();
    if let Some(first) = session
      .chats
      .iter()
      .find(|c| !c.archived && c.snoozed_until.is_none_or(|until| until <= now))
    {
      let page: MessagePage = api.get(&format!("/api/v1/chats/{}/messages?limit=50", first.id)).await?;
      api
        .follow(&format!("/api/v1/chats/{}/events?after={}", first.id, page.cursor))
        .await?;
    }
    Ok(session)
  }

  /// Reading the space's runs as Activity and the chat list's work lines do: those that work or wait, then each chat's latest
  /// settled one.
  pub(crate) async fn runs(&self, api: &mut Api) -> Result<Vec<RunActivity>> {
    let mut runs: Vec<RunActivity> = api.get(&format!("/api/v1/spaces/{}/runs?filter=active", self.space)).await?;
    let recent: Vec<RunActivity> = api.get(&format!("/api/v1/spaces/{}/runs?filter=recent", self.space)).await?;
    runs.extend(recent);
    Ok(runs)
  }

  /// What the Models store reads as the app opens (`loadModels`): the catalog, the account's connections and roles, the models each
  /// keyed provider lists from one of its connections, the models each role may choose, what runs for the caller in the current space,
  /// the media models, and the current space's organization's models.
  pub(crate) async fn models(&self, api: &mut Api) -> Result<AccountModels> {
    api.get::<Value>("/api/v1/models/catalog").await?;
    let account = self.refresh_account(api).await?;
    api.get::<Value>("/api/v1/me/models/media").await?;
    api.get::<Value>(&format!("/api/v1/organizations/{}/models", self.org)).await?;
    Ok(account)
  }

  /// What the Models store reads again after a connection is saved (`refreshAccount`): the account's connections and roles, the models
  /// each keyed provider lists from one of its connections, the models each role may choose, and what runs for the caller in the
  /// current space.
  pub(crate) async fn refresh_account(&self, api: &mut Api) -> Result<AccountModels> {
    let account: AccountModels = api.get("/api/v1/me/models").await?;
    let mut listed = Vec::new();
    for connection in &account.connections {
      if connection.has_key && connection.provider != "openai-compatible" && !listed.contains(&connection.provider) {
        listed.push(connection.provider.clone());
        api.get::<Value>(&format!("/api/v1/me/models/{}/models", connection.id)).await?;
      }
    }
    api.get::<Value>("/api/v1/me/model-roles/main/models").await?;
    api.get::<Value>("/api/v1/me/model-roles/approval/models").await?;
    api.get::<Value>(&format!("/api/v1/spaces/{}/model-setup", self.space)).await?;
    Ok(account)
  }

  /// Only the workspace load's first read, as the test entry of the document stores does (app/testing/api-test-app.tsx).
  pub(crate) async fn bootstrap(api: &mut Api) -> Result<Self> {
    let bootstrap: Value = api.get("/api/v1/data/bootstrap").await?;
    let documents = bootstrap
      .get("documents")
      .and_then(Value::as_object)
      .into_iter()
      .flatten()
      .filter_map(|(name, doc)| Some((name.clone(), (doc.get("revision")?.as_u64()?, doc.get("state")?.clone()))))
      .collect();
    Ok(Self {
      documents,
      ..Self::default()
    })
  }

  /// The chat titled `title`.
  pub(crate) fn chat(&self, title: &str) -> Result<&Chat> {
    self.chats.iter().find(|c| c.title == title).ok_or_else(|| no_such("chat", title))
  }

  /// The bot named `name`.
  pub(crate) fn bot(&self, name: &str) -> Result<&StoredBot> {
    self
      .bots
      .iter()
      .find(|b| b.definition.name == name)
      .ok_or_else(|| no_such("bot", name))
  }

  /// Opens the chat titled `title` from the list.
  pub(crate) async fn open_chat(&self, api: &mut Api, title: &str) -> Result<Opened> {
    let id = self.chat(title)?.id.clone();
    self.open_chat_id(api, &id).await
  }

  /// Opening a chat: its newest page, marking it read when it has news (`markOpened`), then its events.
  pub(crate) async fn open_chat_id(&self, api: &mut Api, id: &str) -> Result<Opened> {
    let page: MessagePage = api.get(&format!("/api/v1/chats/{id}/messages?limit=50")).await?;
    if let Some(chat) = self.chats.iter().find(|c| c.id == id) {
      let woken = chat.snoozed_until.is_some_and(|until| until <= now_ms());
      if chat.unread || woken || chat.unread_marker.is_some() {
        let mut state = json!({ "unread": false, "unreadMarker": null });
        if !woken && let Some(until) = chat.snoozed_until {
          state["snoozedUntil"] = json!(until);
        }
        api.write(Method::PATCH, &format!("/api/v1/chats/{id}/state"), Some(&state)).await?;
      }
    }
    let events = api.follow(&format!("/api/v1/chats/{id}/events?after={}", page.cursor)).await?;
    Ok(Opened { page, events })
  }

  /// A field of a fixture document as the session holds it.
  pub(crate) fn field(&self, document: &str, field: &str) -> Result<Value> {
    self
      .documents
      .get(document)
      .and_then(|(_, state)| state.get(field))
      .cloned()
      .ok_or_else(|| no_such("document field", &format!("{document}.{field}")))
  }

  /// A list field of a fixture document.
  pub(crate) fn list(&self, document: &str, field: &str) -> Result<Vec<Value>> {
    self
      .field(document, field)?
      .as_array()
      .cloned()
      .ok_or_else(|| no_such("list", &format!("{document}.{field}")))
  }

  /// Saves `changes` to a fixture document under the revision the session holds, as the store does (app/src/lib/fixtures.ts).
  pub(crate) async fn save_document(&mut self, api: &mut Api, name: &str, changes: Value) -> Result<()> {
    let revision = self
      .documents
      .get(name)
      .map(|(revision, _)| *revision)
      .ok_or_else(|| no_such("document", name))?;
    let path = format!("/api/v1/data/documents/{name}");
    let request = json!({ "revision": revision, "changes": changes });
    let body = api.write(Method::PATCH, &path, Some(&request)).await?;
    let saved: Document = decode(&path, &body)?;
    self.documents.insert(name.to_owned(), (saved.revision, saved.state));
    Ok(())
  }

  /// Creates a bot as the New bot form does, then the app opens its chat; answers the bot and its chat.
  pub(crate) async fn create_bot(&mut self, api: &mut Api, name: &str) -> Result<(StoredBot, Opened)> {
    self.create_bot_with(api, name, NEW_BOT_COLOR, "").await
  }

  /// Creates the bot of the catalog's template `name`, as its page does: the template's prompt, the color of its place.
  pub(crate) async fn create_bot_from_template(&mut self, api: &mut Api, name: &str) -> Result<(StoredBot, Opened)> {
    let templates = self.list("templates", "templates")?;
    let (place, template) = templates
      .iter()
      .enumerate()
      .find(|(_, t)| t.get("name").and_then(Value::as_str) == Some(name))
      .ok_or_else(|| no_such("template", name))?;
    let prompt = template.get("prompt").and_then(Value::as_str).unwrap_or_default().to_owned();
    let color = BOT_COLORS.get(place % BOT_COLORS.len()).copied().unwrap_or(NEW_BOT_COLOR);
    self.create_bot_with(api, name, color, &prompt).await
  }

  async fn create_bot_with(&mut self, api: &mut Api, name: &str, color: &str, instructions: &str) -> Result<(StoredBot, Opened)> {
    let request = CreateBot {
      space_id: self.space.clone(),
      parent_bot_id: None,
      definition: BotDefinition {
        name: name.to_owned(),
        color: color.to_owned(),
        instructions: instructions.to_owned(),
        ..BotDefinition::default()
      },
    };
    let path = "/api/v1/bots";
    let bot: StoredBot = decode(path, &api.write(Method::POST, path, Some(&request)).await?)?;
    self.bots.push(bot.clone());
    let page: MessagePage = api.get(&format!("/api/v1/chats/{}/messages?limit=50", bot.id)).await?;
    let events = api
      .follow(&format!("/api/v1/chats/{}/events?after={}", bot.id, page.cursor))
      .await?;
    Ok((bot, Opened { page, events }))
  }

  /// Saves one edit of the bot `id` as the bot panel does: a PUT under the revision the last save answered.
  pub(crate) async fn edit_bot(&mut self, api: &mut Api, id: &str, edit: impl FnOnce(&mut BotDefinition)) -> Result<()> {
    self.put_bot(api, id, edit, false).await
  }

  /// An edit of the bot `id` under a revision another device's save made stale: the API refuses it.
  pub(crate) async fn edit_stale_bot(&mut self, api: &mut Api, id: &str, edit: impl FnOnce(&mut BotDefinition)) -> Result<()> {
    self.put_bot(api, id, edit, true).await
  }

  async fn put_bot(&mut self, api: &mut Api, id: &str, edit: impl FnOnce(&mut BotDefinition), stale: bool) -> Result<()> {
    let bot = self.bots.iter_mut().find(|b| b.id == id).ok_or_else(|| no_such("bot", id))?;
    edit(&mut bot.definition);
    let request = SaveBot {
      revision: bot.revision,
      definition: bot.definition.clone(),
    };
    let path = format!("/api/v1/bots/{}", bot.id);
    if stale {
      api.refused_write(Method::PUT, &path, Some(&request), 409).await?;
    } else {
      *bot = decode(&path, &api.write(Method::PUT, &path, Some(&request)).await?)?;
    }
    Ok(())
  }

  /// Deletes the bot `name` (`deleteBot`, app/src/features/bots/state.ts): the bot, the lists read again, then what belongs to it taken
  /// out of the workspace document: its pages and files.
  pub(crate) async fn delete_bot(&mut self, api: &mut Api, name: &str) -> Result<()> {
    let id = self.bot(name)?.id.clone();
    api.write::<Value>(Method::DELETE, &format!("/api/v1/bots/{id}"), None).await?;
    self.bots = api.get("/api/v1/bots").await?;
    let current: Vec<Chat> = api.get("/api/v1/chats").await?;
    let owned = |item: &Value| item.get("botId").and_then(Value::as_str) == Some(id.as_str());
    let keep = |field: &str| -> Result<Vec<Value>> { Ok(self.list("workspace", field)?.into_iter().filter(|i| !owned(i)).collect()) };
    let changes = json!({ "pages": keep("pages")?, "artifacts": keep("artifacts")? });
    self.chats = current;
    self.save_document(api, "workspace", changes).await
  }

  /// Creates a group chat of `bots` named `name`, as the New group form does, then the app opens it.
  pub(crate) async fn create_group(&mut self, api: &mut Api, name: &str, bots: &[&str]) -> Result<()> {
    let bot_ids = bots.iter().map(|b| self.bot(b).map(|b| b.id.clone())).collect::<Result<Vec<_>>>()?;
    let request = CreateGroup {
      space_id: self.space.clone(),
      name: name.to_owned(),
      bot_ids,
    };
    let path = "/api/v1/groups";
    let chat: Chat = decode(path, &api.write(Method::POST, path, Some(&request)).await?)?;
    let page: MessagePage = api.get(&format!("/api/v1/chats/{}/messages?limit=50", chat.id)).await?;
    api
      .follow(&format!("/api/v1/chats/{}/events?after={}", chat.id, page.cursor))
      .await?;
    self.chats.insert(0, chat);
    Ok(())
  }

  /// Changes a chat's own state (`setChat`): a pin, a section.
  pub(crate) async fn set_chat(&mut self, api: &mut Api, title: &str, state: Value) -> Result<()> {
    let id = self.chat(title)?.id.clone();
    api
      .write(Method::PATCH, &format!("/api/v1/chats/{id}/state"), Some(&state))
      .await
      .map(drop)
  }

  /// Creates a section named `name` and moves the chat `title` into it (`createSection`).
  pub(crate) async fn create_section_with(&mut self, api: &mut Api, name: &str, title: &str) -> Result<()> {
    let request = CreateSection {
      space_id: self.space.clone(),
      name: name.to_owned(),
    };
    let path = "/api/v1/sections";
    let section: Section = decode(path, &api.write(Method::POST, path, Some(&request)).await?)?;
    self
      .set_chat(api, title, json!({ "sectionId": section.id, "pinned": false }))
      .await?;
    self.sections.push(section);
    Ok(())
  }

  /// Moves the chat `source` to `target`'s place in the stored order (`reorderChat`) and saves the order.
  pub(crate) async fn reorder(&mut self, api: &mut Api, source: &str, target: &str) -> Result<()> {
    let from = self
      .chats
      .iter()
      .position(|c| c.id == source)
      .ok_or_else(|| no_such("chat", source))?;
    let to = self
      .chats
      .iter()
      .position(|c| c.id == target)
      .ok_or_else(|| no_such("chat", target))?;
    let moved = self.chats.remove(from);
    self.chats.insert(to, moved);
    let order = json!({ "chatIds": self.chats.iter().map(|c| &c.id).collect::<Vec<_>>() });
    api.write(Method::PUT, "/api/v1/chats/order", Some(&order)).await.map(drop)
  }

  /// The bot chats listed in the same sidebar group as `id`, in order (`sidebarGroups`, `moveRow`): pinned ones together, else those of
  /// its section, else the rest.
  pub(crate) fn group_bot_rows(&self, id: &str) -> Result<Vec<String>> {
    let chat = self.chats.iter().find(|c| c.id == id).ok_or_else(|| no_such("chat", id))?;
    let now = now_ms();
    let known: BTreeSet<&str> = self
      .sections
      .iter()
      .filter(|s| s.space_id == chat.space_id)
      .map(|s| s.id.as_str())
      .collect();
    let section = |c: &Chat| c.section_id.clone().filter(|s| known.contains(s.as_str()));
    Ok(
      self
        .chats
        .iter()
        .filter(|c| c.space_id == chat.space_id && !c.archived && c.snoozed_until.is_none_or(|until| until <= now))
        .filter(|c| c.pinned == chat.pinned && (chat.pinned || section(c) == section(chat)))
        .filter(|c| c.bot_ids.len() == 1)
        .map(|c| c.id.clone())
        .collect(),
    )
  }

  /// Creates a private space named `name` in the personal organization, then reads the organizations again.
  pub(crate) async fn create_space(&mut self, api: &mut Api, name: &str) -> Result<String> {
    let path = format!("/api/v1/orgs/{}/spaces", self.org);
    let space: Value = decode(&path, &api.write(Method::POST, &path, Some(&json!({ "name": name }))).await?)?;
    api.get::<Value>("/api/v1/orgs").await?;
    space
      .get("id")
      .and_then(Value::as_str)
      .map(str::to_owned)
      .ok_or_else(|| no_such("space id", name))
  }

  /// Deletes the space `id`, then reads the organizations, bots, chats and sections again.
  pub(crate) async fn delete_space(&mut self, api: &mut Api, id: &str) -> Result<()> {
    api
      .write::<Value>(Method::DELETE, &format!("/api/v1/orgs/{}/spaces/{id}", self.org), None)
      .await?;
    api.get::<Value>("/api/v1/orgs").await?;
    self.bots = api.get("/api/v1/bots").await?;
    self.chats = api.get("/api/v1/chats").await?;
    self.sections = api.get("/api/v1/sections").await?;
    Ok(())
  }
}

/// Sends `text` to a chat as the composer does, answering the message `reply_to` when given; answers the new message's id.
pub(crate) async fn send_message(api: &mut Api, chat: &str, text: &str, reply_to: Option<&str>) -> Result<String> {
  let message = SendMessage {
    id: Uuid::now_v7().to_string(),
    blocks: vec![MessageBlock::Text(TextBlock { text: text.to_owned() })],
    reply_to_message_id: reply_to.map(str::to_owned),
  };
  api
    .write(Method::POST, &format!("/api/v1/chats/{chat}/messages"), Some(&message))
    .await?;
  Ok(message.id)
}

/// Waits on a chat's events for a bot's reply: a bot's message, not the update of a question of its that was just answered.
pub(crate) async fn bot_reply(api: &mut Api, events: &mut Stream) -> Result<()> {
  api
    .until(events, "a bot's reply", REPLY_WITHIN, |event| {
      matches!(&event.kind, ChatEventKind::Message { message } if message.role == MessageRole::Bot
        && !message.blocks.iter().any(|block| matches!(block, MessageBlock::Ask(ask) if ask.status == Some(AskStatus::Answered))))
    })
    .await
}

/// Waits on a chat's events for a bot's run to end: completed, failed or cancelled.
pub(crate) async fn run_end(api: &mut Api, events: &mut Stream) -> Result<()> {
  api
    .until(events, "a run's end", REPLY_WITHIN, |event| {
      matches!(&event.kind, ChatEventKind::Run { run } if matches!(run.status, RunState::Completed | RunState::Failed | RunState::Cancelled))
    })
    .await
}

/// Opening a bot's Routines tab (`useRoutines`): the bot's routines.
pub(crate) async fn open_routines(api: &mut Api, bot: &str) -> Result<Vec<Routine>> {
  api.get(&format!("/api/v1/bots/{bot}/routines")).await
}

/// The routine `name` among `routines`.
pub(crate) fn routine<'a>(routines: &'a [Routine], name: &str) -> Result<&'a Routine> {
  routines.iter().find(|r| r.name == name).ok_or_else(|| no_such("routine", name))
}

/// Opening a routine's editor, and each time it hears of the routine's runs (`RoutineHistory`): the newest page of its history.
pub(crate) async fn routine_history(api: &mut Api, routine: &str) -> Result<Vec<RoutineRun>> {
  api
    .get(&format!("/api/v1/routines/{routine}/runs?limit={ROUTINE_RUNS_FIRST_PAGE}"))
    .await
}

/// Creates a routine of the bot `bot` replying in its own chat, active, in the routine tests' zone, as the editor's Create routine does.
pub(crate) async fn create_routine(api: &mut Api, bot: &str, name: &str, instruction: &str, cron: &str) -> Result<Routine> {
  let request = CreateRoutine {
    name: name.to_owned(),
    instruction: instruction.to_owned(),
    crons: vec![cron.to_owned()],
    timezone: ROUTINE_TIME_ZONE.to_owned(),
    active: true,
    thread_id: None,
    model_provider: None,
    model_id: None,
    thinking_level: None,
  };
  let path = format!("/api/v1/bots/{bot}/routines");
  decode(&path, &api.write(Method::POST, &path, Some(&request)).await?)
}

/// What the editor's Save and its Active switch send for `routine` after `edit`: everything a person sets, under the revision read.
fn save_request(routine: &Routine, edit: impl FnOnce(&mut SaveRoutine)) -> SaveRoutine {
  let mut request = SaveRoutine {
    revision: routine.revision,
    name: routine.name.clone(),
    instruction: routine.instruction.clone(),
    crons: routine.crons.clone(),
    timezone: routine.timezone.clone(),
    active: routine.active,
    model_provider: None,
    model_id: None,
    thinking_level: None,
  };
  edit(&mut request);
  request
}

/// Saves one change of `routine` as the editor's Save or its Active switch does; answers the routine as saved.
pub(crate) async fn save_routine(api: &mut Api, routine: &Routine, edit: impl FnOnce(&mut SaveRoutine)) -> Result<Routine> {
  let path = format!("/api/v1/routines/{}", routine.id);
  let request = save_request(routine, edit);
  decode(&path, &api.write(Method::PUT, &path, Some(&request)).await?)
}

/// A change of `routine` the API refuses with `status` (422: the bot has as many active routines as it may).
pub(crate) async fn refused_routine_save(api: &mut Api, routine: &Routine, status: u16, edit: impl FnOnce(&mut SaveRoutine)) -> Result<()> {
  let path = format!("/api/v1/routines/{}", routine.id);
  let request = save_request(routine, edit);
  api.refused_write(Method::PUT, &path, Some(&request), status).await.map(drop)
}

/// Runs the routine `routine` now as Run now does, under a new run id.
pub(crate) async fn run_routine(api: &mut Api, routine: &str) -> Result<()> {
  let request = RunRoutine {
    id: Uuid::now_v7().to_string(),
  };
  api
    .write(Method::POST, &format!("/api/v1/routines/{routine}/runs"), Some(&request))
    .await
    .map(drop)
}

/// Deletes the routine `routine` as the editor's Delete does, once confirmed.
pub(crate) async fn delete_routine(api: &mut Api, routine: &str) -> Result<()> {
  api
    .write::<Value>(Method::DELETE, &format!("/api/v1/routines/{routine}"), None)
    .await
    .map(drop)
}

/// The text a person types, as the field holds it after each key.
pub(crate) fn keystrokes(text: &str) -> impl Iterator<Item = &str> {
  text
    .char_indices()
    .filter_map(|(at, c)| at.checked_add(c.len_utf8()).and_then(|end| text.get(..end)))
}

/// The answer `body` of the request to `path`, decoded.
pub(crate) fn decode<T: DeserializeOwned>(path: &str, body: &str) -> Result<T> {
  serde_json::from_str(body).map_err(|source| Error::Decode {
    path: path.to_owned(),
    source,
  })
}

pub(crate) fn no_such(kind: &'static str, name: &str) -> Error {
  Error::NoSuch {
    kind,
    name: name.to_owned(),
  }
}

/// Now in milliseconds since the epoch, as chats' snooze times are.
fn now_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}
