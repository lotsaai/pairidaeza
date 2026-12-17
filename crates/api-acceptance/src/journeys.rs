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

const REPLY_WITHIN: Duration = Duration::from_secs(60);

const BOT_COLORS: [&str; 7] = ["#3EC5A8", "#F5A03C", "#6A6BF5", "#9B5CF6", "#3B82F6", "#F2622A", "#D9508A"];
const NEW_BOT_COLOR: &str = "#3EC5A8";

pub(crate) const ROUTINE_TIME_ZONE: &str = "Europe/Berlin";

const ROUTINE_RUNS_FIRST_PAGE: u32 = 5;

#[derive(Debug, Deserialize)]
struct Document {
  revision: u64,
  state: Value,
}

#[derive(Debug)]
pub(crate) struct Opened {
  pub(crate) page: MessagePage,
  pub(crate) events: Stream,
}

impl Opened {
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

#[derive(Debug, Default)]
pub(crate) struct Session {
  pub(crate) chats: Vec<Chat>,
  pub(crate) sections: Vec<Section>,
  pub(crate) bots: Vec<StoredBot>,
  pub(crate) space: String,
  pub(crate) org: String,
  pub(crate) account: AccountModels,
  documents: BTreeMap<String, (u64, Value)>,
}

impl Session {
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
    api.get::<Value>(&format!("/api/v1/spaces/{}/policy", session.space)).await?;
    api.get::<Value>("/api/v1/me/approvals/mode").await?;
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

  pub(crate) async fn runs(&self, api: &mut Api) -> Result<Vec<RunActivity>> {
    let mut runs: Vec<RunActivity> = api.get(&format!("/api/v1/spaces/{}/runs?filter=active", self.space)).await?;
    let recent: Vec<RunActivity> = api.get(&format!("/api/v1/spaces/{}/runs?filter=recent", self.space)).await?;
    runs.extend(recent);
    Ok(runs)
  }

  pub(crate) async fn models(&self, api: &mut Api) -> Result<AccountModels> {
    api.get::<Value>("/api/v1/models/catalog").await?;
    let account = self.refresh_account(api).await?;
    api.get::<Value>("/api/v1/me/models/media").await?;
    api.get::<Value>(&format!("/api/v1/organizations/{}/models", self.org)).await?;
    Ok(account)
  }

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

  pub(crate) fn chat(&self, title: &str) -> Result<&Chat> {
    self.chats.iter().find(|c| c.title == title).ok_or_else(|| no_such("chat", title))
  }

  pub(crate) fn bot(&self, name: &str) -> Result<&StoredBot> {
    self
      .bots
      .iter()
      .find(|b| b.definition.name == name)
      .ok_or_else(|| no_such("bot", name))
  }

  pub(crate) async fn open_chat(&self, api: &mut Api, title: &str) -> Result<Opened> {
    let id = self.chat(title)?.id.clone();
    self.open_chat_id(api, &id).await
  }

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

  pub(crate) fn field(&self, document: &str, field: &str) -> Result<Value> {
    self
      .documents
      .get(document)
      .and_then(|(_, state)| state.get(field))
      .cloned()
      .ok_or_else(|| no_such("document field", &format!("{document}.{field}")))
  }

  pub(crate) fn list(&self, document: &str, field: &str) -> Result<Vec<Value>> {
    self
      .field(document, field)?
      .as_array()
      .cloned()
      .ok_or_else(|| no_such("list", &format!("{document}.{field}")))
  }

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

  pub(crate) async fn create_bot(&mut self, api: &mut Api, name: &str) -> Result<(StoredBot, Opened)> {
    self.create_bot_with(api, name, NEW_BOT_COLOR, "").await
  }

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

  pub(crate) async fn edit_bot(&mut self, api: &mut Api, id: &str, edit: impl FnOnce(&mut BotDefinition)) -> Result<()> {
    self.put_bot(api, id, edit, false).await
  }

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

  pub(crate) async fn set_chat(&mut self, api: &mut Api, title: &str, state: Value) -> Result<()> {
    let id = self.chat(title)?.id.clone();
    api
      .write(Method::PATCH, &format!("/api/v1/chats/{id}/state"), Some(&state))
      .await
      .map(drop)
  }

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

pub(crate) async fn bot_reply(api: &mut Api, events: &mut Stream) -> Result<()> {
  api
    .until(events, "a bot's reply", REPLY_WITHIN, |event| {
      matches!(&event.kind, ChatEventKind::Message { message } if message.role == MessageRole::Bot
        && !message.blocks.iter().any(|block| matches!(block, MessageBlock::Ask(ask) if ask.status == Some(AskStatus::Answered))))
    })
    .await
}

pub(crate) async fn run_end(api: &mut Api, events: &mut Stream) -> Result<()> {
  api
    .until(events, "a run's end", REPLY_WITHIN, |event| {
      matches!(&event.kind, ChatEventKind::Run { run } if matches!(run.status, RunState::Completed | RunState::Failed | RunState::Cancelled))
    })
    .await
}

pub(crate) async fn open_routines(api: &mut Api, bot: &str) -> Result<Vec<Routine>> {
  api.get(&format!("/api/v1/bots/{bot}/routines")).await
}

pub(crate) fn routine<'a>(routines: &'a [Routine], name: &str) -> Result<&'a Routine> {
  routines.iter().find(|r| r.name == name).ok_or_else(|| no_such("routine", name))
}

pub(crate) async fn routine_history(api: &mut Api, routine: &str) -> Result<Vec<RoutineRun>> {
  api
    .get(&format!("/api/v1/routines/{routine}/runs?limit={ROUTINE_RUNS_FIRST_PAGE}"))
    .await
}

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

pub(crate) async fn save_routine(api: &mut Api, routine: &Routine, edit: impl FnOnce(&mut SaveRoutine)) -> Result<Routine> {
  let path = format!("/api/v1/routines/{}", routine.id);
  let request = save_request(routine, edit);
  decode(&path, &api.write(Method::PUT, &path, Some(&request)).await?)
}

pub(crate) async fn refused_routine_save(api: &mut Api, routine: &Routine, status: u16, edit: impl FnOnce(&mut SaveRoutine)) -> Result<()> {
  let path = format!("/api/v1/routines/{}", routine.id);
  let request = save_request(routine, edit);
  api.refused_write(Method::PUT, &path, Some(&request), status).await.map(drop)
}

pub(crate) async fn run_routine(api: &mut Api, routine: &str) -> Result<()> {
  let request = RunRoutine {
    id: Uuid::now_v7().to_string(),
  };
  api
    .write(Method::POST, &format!("/api/v1/routines/{routine}/runs"), Some(&request))
    .await
    .map(drop)
}

pub(crate) async fn delete_routine(api: &mut Api, routine: &str) -> Result<()> {
  api
    .write::<Value>(Method::DELETE, &format!("/api/v1/routines/{routine}"), None)
    .await
    .map(drop)
}

pub(crate) fn keystrokes(text: &str) -> impl Iterator<Item = &str> {
  text
    .char_indices()
    .filter_map(|(at, c)| at.checked_add(c.len_utf8()).and_then(|end| text.get(..end)))
}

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

fn now_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}
