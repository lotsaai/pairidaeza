//! HTTP representations of a bot's routines: an instruction the bot runs on a schedule, and the history of its runs.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

use crate::{RunError, RunState, ThinkingLevel, threads::present};

/// A page of a routine's history holds this many runs unless the request says otherwise.
pub const ROUTINE_RUNS_PAGE_DEFAULT: u32 = 20;

/// A page of a routine's history holds at most this many runs.
pub const ROUTINE_RUNS_PAGE_MAX: u32 = 100;

/// A routine's name holds at most this many characters.
pub const ROUTINE_NAME_MAX: u64 = 200;

/// A routine's instruction holds at most this many characters.
pub const ROUTINE_INSTRUCTION_MAX: u64 = 100_000;

/// A bot's routine.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Routine {
  /// The routine's identifier.
  pub id: String,
  /// The bot that runs it.
  pub bot_id: String,
  /// The chat its runs reply in: the bot's own, or a group the bot is in.
  pub thread_id: String,
  /// The person who created it, whose models and keys its runs use.
  pub creator_id: String,
  /// Its name.
  pub name: String,
  /// What the bot is told to do on each run.
  pub instruction: String,
  /// When it runs: cron patterns of minute granularity.
  pub crons: Vec<String>,
  /// The IANA time zone its patterns are read in.
  pub timezone: String,
  /// Whether it runs on its schedule.
  pub active: bool,
  /// Its next slot, RFC 3339; absent while it is not active.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_run_at: Option<String>,
  /// Its last slot that ran, RFC 3339; absent before its first.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_run_at: Option<String>,
  /// How many of its runs failed the same way in a row.
  pub failures: u32,
  /// When it was paused after failing, RFC 3339; absent while it is not paused.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub paused_at: Option<String>,
  /// Optimistic concurrency revision.
  pub revision: u64,
  /// The provider of the model its runs use instead of their bot's; absent when they follow the bot.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_provider: Option<String>,
  /// The model its runs use instead of their bot's.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_id: Option<String>,
  /// How hard that model thinks; absent leaves it to the model's connection.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ThinkingLevel>,
}

/// A new routine of a bot.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateRoutine {
  /// Its name.
  #[validate(length(min = 1, max = ROUTINE_NAME_MAX))]
  pub name: String,
  /// What the bot is told to do on each run.
  #[validate(length(min = 1, max = ROUTINE_INSTRUCTION_MAX))]
  pub instruction: String,
  /// When it runs: one or more cron patterns of minute granularity.
  pub crons: Vec<String>,
  /// The IANA time zone its patterns are read in.
  pub timezone: String,
  /// Whether it runs on its schedule.
  pub active: bool,
  /// The group chat its runs reply in; the bot's own chat when absent.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thread_id: Option<String>,
  /// The provider of the model its runs use instead of their bot's; set with `model_id`, or neither.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 80))]
  pub model_provider: Option<String>,
  /// The model its runs use instead of their bot's.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 200))]
  pub model_id: Option<String>,
  /// How hard that model thinks; only with a model.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ThinkingLevel>,
}

/// Replace what a person set on a routine at its expected revision.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveRoutine {
  /// Revision previously read.
  pub revision: u64,
  /// Its name.
  #[validate(length(min = 1, max = ROUTINE_NAME_MAX))]
  pub name: String,
  /// What the bot is told to do on each run.
  #[validate(length(min = 1, max = ROUTINE_INSTRUCTION_MAX))]
  pub instruction: String,
  /// When it runs: one or more cron patterns of minute granularity.
  pub crons: Vec<String>,
  /// The IANA time zone its patterns are read in.
  pub timezone: String,
  /// Whether it runs on its schedule.
  pub active: bool,
  /// The provider of the model its runs use instead of their bot's; null clears it, and leaving it out keeps it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<String>, nullable)]
  #[validate(length(min = 1, max = 80))]
  pub model_provider: Option<Option<String>>,
  /// The model its runs use instead of their bot's; null clears it, and leaving it out keeps it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<String>, nullable)]
  #[validate(length(min = 1, max = 200))]
  pub model_id: Option<Option<String>>,
  /// How hard that model thinks; null clears it, and leaving it out keeps it unless the model changes, which resets it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<ThinkingLevel>, nullable)]
  pub thinking_level: Option<Option<ThinkingLevel>>,
}

/// Run a routine now. Its identifier is chosen by the client, so sending the same request again runs nothing more.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRoutine {
  /// The new run's identifier: a UUIDv7.
  pub id: String,
}

/// Which page of a routine's history to read.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, IntoParams, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct RoutineRunsQuery {
  /// Return runs older than this one; the newest runs when absent.
  pub before: Option<String>,
  /// How many runs, 1 to 100; 20 when absent.
  #[validate(range(min = 1, max = ROUTINE_RUNS_PAGE_MAX))]
  pub limit: Option<u32>,
}

/// One run of a routine, as its history shows it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoutineRun {
  /// The run's identifier.
  pub id: String,
  /// Where it is now.
  pub status: RunState,
  /// Why it failed, for a failed run.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<RunError>,
  /// The slot it ran for, RFC 3339; absent for a run started by hand.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slot_at: Option<String>,
  /// Whether it ran after its slot had passed, as after downtime.
  pub late: bool,
  /// The first message it wrote; absent before it wrote one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub first_message_id: Option<String>,
}
