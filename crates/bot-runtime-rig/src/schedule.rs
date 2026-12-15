//! The schedule tools: a bot creates, lists, changes and cancels its routines from chat, and creates routines for the other bots of its
//! space, as the person whose message the run answers. Each tool calls the runtime's routine operations as that person, so the
//! routine is checked and authorized where every routine is. What the runtime refuses, the model reads in the runtime's words.

use std::sync::Arc;

use bot_runtime::{BotId, Error, Host, Routine, RoutineDraft, RoutineId, Routines, Schedule, ThreadId};
use jiff::civil::DateTime;
use rig_agent::AgentBuilder;
use rig_core::tool::{Tool, ToolContext, ToolExecutionError};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{run::Tools, runtime::RigRuntime};

/// The name of the tool that creates one of the bot's routines.
const SCHEDULE_CREATE: &str = "schedule_create";

/// The name of the tool that lists the bot's routines.
const SCHEDULE_LIST: &str = "schedule_list";

/// The name of the tool that changes, pauses or resumes one of the bot's routines.
const SCHEDULE_UPDATE: &str = "schedule_update";

/// The name of the tool that cancels one of the bot's routines.
const SCHEDULE_CANCEL: &str = "schedule_cancel";

/// The name of the tool that creates a routine of another bot of the space.
const CREATE_CHILD_ROUTINE: &str = "create_child_routine";

/// How the tools describe a schedule's two forms, for the model.
const WHEN: &str = "Give either `crons`, five-field cron patterns evaluated in `timezone`, or `at`, a local date and time \
  (YYYY-MM-DDTHH:MM) in `timezone` for a one-time reminder; never both.";

/// Who the tools act for and where: the run's person, as the host verified them, and the bot and thread of the run.
struct Scope<H: Host> {
  /// The runtime whose routine operations the tools call.
  runtime: RigRuntime<H>,
  /// The person the run works for.
  caller: H::Caller,
  /// The bot that runs.
  bot: BotId,
  /// The thread the run replies in.
  thread: ThreadId,
}

/// The schedule tools of one run.
pub(crate) struct ScheduleTools<H: Host> {
  /// Who they act for and where.
  scope: Arc<Scope<H>>,
}

impl<H: Host> ScheduleTools<H> {
  /// The schedule tools of a run of `bot` in `thread`, acting as `caller`.
  pub(crate) fn new(runtime: RigRuntime<H>, caller: H::Caller, bot: BotId, thread: ThreadId) -> Self {
    Self {
      scope: Arc::new(Scope {
        runtime,
        caller,
        bot,
        thread,
      }),
    }
  }
}

impl<H: Host> Tools for ScheduleTools<H> {
  fn add(&self, agent: AgentBuilder) -> AgentBuilder {
    agent
      .tool(ScheduleCreate(Arc::clone(&self.scope)))
      .tool(ScheduleList(Arc::clone(&self.scope)))
      .tool(ScheduleUpdate(Arc::clone(&self.scope)))
      .tool(ScheduleCancel(Arc::clone(&self.scope)))
      .tool(CreateChildRoutine(Arc::clone(&self.scope)))
  }
}

/// What the runtime refused, in its words for the model; a host failure stays a failure.
fn refused(error: Error) -> ToolExecutionError {
  match error {
    Error::Host(_) => ToolExecutionError::from_error(error),
    other => ToolExecutionError::refused(other.to_string()),
  }
}

/// The schedule of `crons` or `at`, evaluated in `timezone`.
fn schedule(crons: Option<Vec<String>>, at: Option<String>, timezone: &str) -> Result<Schedule, ToolExecutionError> {
  match (crons, at) {
    (Some(crons), None) => Schedule::new(crons, timezone).map_err(refused),
    (None, Some(at)) => {
      let local: DateTime = at
        .parse()
        .map_err(|error| ToolExecutionError::refused(format!("{at:?} is not a local date and time like 2026-12-24T09:00: {error}")))?;
      Schedule::once(local, timezone).map_err(refused)
    }
    _ => Err(ToolExecutionError::refused("give either crons or at, not both and not neither")),
  }
}

/// A routine as the model reads it, on one line.
fn line(routine: &Routine) -> String {
  let crons: Vec<&str> = routine.schedule.crons().collect();
  let state = match (routine.active, routine.next_run_at) {
    (true, Some(next)) => format!("active, next run {next}"),
    _ if routine.paused_at.is_some() => "paused after repeated failures".to_owned(),
    _ => "paused".to_owned(),
  };
  format!(
    "{} \u{2014} \u{201c}{}\u{201d} ({} in {}), {state}",
    routine.id,
    routine.name,
    crons.join(", "),
    routine.schedule.zone()
  )
}

/// The JSON schema of a schedule's fields, shared by the tools that set one.
fn schedule_properties() -> Value {
  json!({
    "crons": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
    "at": { "type": "string", "description": "A local date and time, YYYY-MM-DDTHH:MM." },
    "timezone": { "type": "string", "description": "An IANA time zone, such as Europe/Berlin." }
  })
}

/// The arguments of `schedule_create`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Create {
  /// The routine's name.
  name: String,
  /// What the bot does on each run.
  instruction: String,
  /// Its cron patterns.
  crons: Option<Vec<String>>,
  /// Its one-time local date and time.
  at: Option<String>,
  /// The zone both are read in.
  timezone: String,
}

/// `schedule_create`: creates a routine of the bot, replying in this chat.
struct ScheduleCreate<H: Host>(Arc<Scope<H>>);

impl<H: Host> Tool for ScheduleCreate<H> {
  const NAME: &'static str = SCHEDULE_CREATE;
  type Args = Create;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    format!("Schedule work you will do on your own, replying in this chat, as the person asking. {WHEN}")
  }

  fn parameters(&self) -> Value {
    let mut properties = schedule_properties();
    if let Some(fields) = properties.as_object_mut() {
      fields.insert("name".to_owned(), json!({ "type": "string" }));
      fields.insert(
        "instruction".to_owned(),
        json!({ "type": "string", "description": "What to do on each run." }),
      );
    }
    json!({ "type": "object", "properties": properties, "required": ["name", "instruction", "timezone"], "additionalProperties": false })
  }

  async fn call(&self, _context: &mut ToolContext, args: Create) -> Result<String, ToolExecutionError> {
    let scope = &self.0;
    let draft = RoutineDraft {
      name: args.name,
      instruction: args.instruction,
      schedule: schedule(args.crons, args.at, &args.timezone)?,
      active: true,
      model: None,
    };
    let routine = scope
      .runtime
      .create_routine(&scope.caller, &scope.bot, &scope.thread, draft)
      .await
      .map_err(refused)?;
    Ok(format!("Scheduled: {}", line(&routine)))
  }
}

/// The arguments of `schedule_list`: none; whatever the model sends is ignored.
type List = Value;

/// `schedule_list`: the bot's routines.
struct ScheduleList<H: Host>(Arc<Scope<H>>);

impl<H: Host> Tool for ScheduleList<H> {
  const NAME: &'static str = SCHEDULE_LIST;
  type Args = List;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    "List your routines, with their identifiers, schedules and whether they are active.".to_owned()
  }

  fn parameters(&self) -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
  }

  async fn call(&self, _context: &mut ToolContext, _args: List) -> Result<String, ToolExecutionError> {
    let scope = &self.0;
    let routines = scope.runtime.routines(&scope.caller, &scope.bot).await.map_err(refused)?;
    if routines.is_empty() {
      return Ok("You have no routines.".to_owned());
    }
    Ok(routines.iter().map(line).collect::<Vec<_>>().join("\n"))
  }
}

/// The bot's routine `id`, read as the run's person; another bot's routine is refused as not found.
async fn own<H: Host>(scope: &Scope<H>, id: &str) -> Result<Routine, ToolExecutionError> {
  let id: RoutineId = id.parse().map_err(refused)?;
  let routine = scope.runtime.routine(&scope.caller, &id).await.map_err(refused)?;
  if routine.bot != scope.bot {
    return Err(refused(Error::NotFound));
  }
  Ok(routine)
}

/// The arguments of `schedule_update`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Update {
  /// The routine.
  routine_id: String,
  /// Its new name.
  name: Option<String>,
  /// Its new instruction.
  instruction: Option<String>,
  /// Its new cron patterns.
  crons: Option<Vec<String>>,
  /// Its new one-time local date and time.
  at: Option<String>,
  /// The zone its new schedule is read in; its current zone when not given.
  timezone: Option<String>,
  /// Whether it runs: `false` pauses it, `true` resumes it.
  active: Option<bool>,
}

/// `schedule_update`: changes, pauses or resumes one of the bot's routines.
struct ScheduleUpdate<H: Host>(Arc<Scope<H>>);

impl<H: Host> Tool for ScheduleUpdate<H> {
  const NAME: &'static str = SCHEDULE_UPDATE;
  type Args = Update;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    format!("Change one of your routines: its name, instruction or schedule, or pause (active false) or resume it. {WHEN}")
  }

  fn parameters(&self) -> Value {
    let mut properties = schedule_properties();
    if let Some(fields) = properties.as_object_mut() {
      fields.insert("routine_id".to_owned(), json!({ "type": "string" }));
      fields.insert("name".to_owned(), json!({ "type": "string" }));
      fields.insert("instruction".to_owned(), json!({ "type": "string" }));
      fields.insert("active".to_owned(), json!({ "type": "boolean" }));
    }
    json!({ "type": "object", "properties": properties, "required": ["routine_id"], "additionalProperties": false })
  }

  async fn call(&self, _context: &mut ToolContext, args: Update) -> Result<String, ToolExecutionError> {
    let scope = &self.0;
    let current = own(scope, &args.routine_id).await?;
    let timezone = args.timezone.unwrap_or_else(|| current.schedule.zone().to_owned());
    let schedule = if args.crons.is_some() || args.at.is_some() {
      schedule(args.crons, args.at, &timezone)?
    } else {
      Schedule::new(current.schedule.crons(), &timezone).map_err(refused)?
    };
    let draft = RoutineDraft {
      name: args.name.unwrap_or(current.name),
      instruction: args.instruction.unwrap_or(current.instruction),
      schedule,
      active: args.active.unwrap_or(current.active),
      model: current.model,
    };
    let routine = scope
      .runtime
      .update_routine(&scope.caller, &current.id, current.revision, draft)
      .await
      .map_err(refused)?;
    Ok(format!("Updated: {}", line(&routine)))
  }
}

/// The arguments of `schedule_cancel`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cancel {
  /// The routine.
  routine_id: Option<String>,
  /// The routine's exact name.
  name: Option<String>,
}

/// `schedule_cancel`: deletes one of the bot's routines, by identifier or exact name.
struct ScheduleCancel<H: Host>(Arc<Scope<H>>);

impl<H: Host> Tool for ScheduleCancel<H> {
  const NAME: &'static str = SCHEDULE_CANCEL;
  type Args = Cancel;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    "Cancel one of your routines for good, by its identifier or its exact name.".to_owned()
  }

  fn parameters(&self) -> Value {
    json!({
      "type": "object",
      "properties": { "routine_id": { "type": "string" }, "name": { "type": "string" } },
      "additionalProperties": false
    })
  }

  async fn call(&self, _context: &mut ToolContext, args: Cancel) -> Result<String, ToolExecutionError> {
    let scope = &self.0;
    let routine = match (args.routine_id, args.name) {
      (Some(id), _) => own(scope, &id).await?,
      (None, Some(name)) => {
        let routines = scope.runtime.routines(&scope.caller, &scope.bot).await.map_err(refused)?;
        let mut named = routines.into_iter().filter(|routine| routine.name == name);
        match (named.next(), named.next()) {
          (Some(routine), None) => routine,
          (Some(_), Some(_)) => {
            return Err(ToolExecutionError::refused(format!(
              "several routines are named {name:?}; give its identifier"
            )));
          }
          (None, _) => return Err(ToolExecutionError::refused(format!("no routine is named {name:?}"))),
        }
      }
      (None, None) => return Err(ToolExecutionError::refused("give the routine's identifier or its exact name")),
    };
    scope.runtime.delete_routine(&scope.caller, &routine.id).await.map_err(refused)?;
    Ok(format!("Cancelled \u{201c}{}\u{201d}.", routine.name))
  }
}

/// The arguments of `create_child_routine`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Child {
  /// The other bot.
  bot_id: String,
  /// The routine's name.
  name: String,
  /// What that bot does on each run.
  instruction: String,
  /// Its cron patterns.
  crons: Option<Vec<String>>,
  /// Its one-time local date and time.
  at: Option<String>,
  /// The zone both are read in.
  timezone: String,
}

/// `create_child_routine`: creates a routine of another bot of the space, replying in that bot's own chat.
struct CreateChildRoutine<H: Host>(Arc<Scope<H>>);

impl<H: Host> Tool for CreateChildRoutine<H> {
  const NAME: &'static str = CREATE_CHILD_ROUTINE;
  type Args = Child;
  type Output = String;
  type Error = ToolExecutionError;

  fn description(&self) -> String {
    format!("Schedule work for another bot of this space, which replies in its own chat, as the person asking. {WHEN}")
  }

  fn parameters(&self) -> Value {
    let mut properties = schedule_properties();
    if let Some(fields) = properties.as_object_mut() {
      fields.insert("bot_id".to_owned(), json!({ "type": "string" }));
      fields.insert("name".to_owned(), json!({ "type": "string" }));
      fields.insert(
        "instruction".to_owned(),
        json!({ "type": "string", "description": "What that bot does on each run." }),
      );
    }
    json!({
      "type": "object",
      "properties": properties,
      "required": ["bot_id", "name", "instruction", "timezone"],
      "additionalProperties": false
    })
  }

  async fn call(&self, _context: &mut ToolContext, args: Child) -> Result<String, ToolExecutionError> {
    let scope = &self.0;
    let bot: BotId = args.bot_id.parse().map_err(refused)?;
    let draft = RoutineDraft {
      name: args.name,
      instruction: args.instruction,
      schedule: schedule(args.crons, args.at, &args.timezone)?,
      active: true,
      model: None,
    };
    let routine = scope
      .runtime
      .create_routine(&scope.caller, &bot, &ThreadId::from(bot), draft)
      .await
      .map_err(refused)?;
    Ok(format!("Scheduled for that bot: {}", line(&routine)))
  }
}
