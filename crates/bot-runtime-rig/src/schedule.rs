use std::sync::Arc;

use bot_runtime::{BotId, Error, Host, Routine, RoutineDraft, RoutineId, Routines, Schedule, ThreadId};
use jiff::civil::DateTime;
use rig_agent::AgentBuilder;
use rig_core::tool::{Tool, ToolContext, ToolExecutionError};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{run::Tools, runtime::RigRuntime};

const SCHEDULE_CREATE: &str = "schedule_create";

const SCHEDULE_LIST: &str = "schedule_list";

const SCHEDULE_UPDATE: &str = "schedule_update";

const SCHEDULE_CANCEL: &str = "schedule_cancel";

const CREATE_CHILD_ROUTINE: &str = "create_child_routine";

const WHEN: &str = "Give either `crons`, five-field cron patterns evaluated in `timezone`, or `at`, a local date and time \
  (YYYY-MM-DDTHH:MM) in `timezone` for a one-time reminder; never both.";

struct Scope<H: Host> {
  runtime: RigRuntime<H>,
  caller: H::Caller,
  bot: BotId,
  thread: ThreadId,
}

pub(crate) struct ScheduleTools<H: Host> {
  scope: Arc<Scope<H>>,
}

impl<H: Host> ScheduleTools<H> {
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

fn refused(error: Error) -> ToolExecutionError {
  match error {
    Error::Host(_) => ToolExecutionError::from_error(error),
    other => ToolExecutionError::refused(other.to_string()),
  }
}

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

fn schedule_properties() -> Value {
  json!({
    "crons": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
    "at": { "type": "string", "description": "A local date and time, YYYY-MM-DDTHH:MM." },
    "timezone": { "type": "string", "description": "An IANA time zone, such as Europe/Berlin." }
  })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Create {
  name: String,
  instruction: String,
  crons: Option<Vec<String>>,
  at: Option<String>,
  timezone: String,
}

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

type List = Value;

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

async fn own<H: Host>(scope: &Scope<H>, id: &str) -> Result<Routine, ToolExecutionError> {
  let id: RoutineId = id.parse().map_err(refused)?;
  let routine = scope.runtime.routine(&scope.caller, &id).await.map_err(refused)?;
  if routine.bot != scope.bot {
    return Err(refused(Error::NotFound));
  }
  Ok(routine)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Update {
  routine_id: String,
  name: Option<String>,
  instruction: Option<String>,
  crons: Option<Vec<String>>,
  at: Option<String>,
  timezone: Option<String>,
  active: Option<bool>,
}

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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cancel {
  routine_id: Option<String>,
  name: Option<String>,
}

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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Child {
  bot_id: String,
  name: String,
  instruction: String,
  crons: Option<Vec<String>>,
  at: Option<String>,
  timezone: String,
}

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
