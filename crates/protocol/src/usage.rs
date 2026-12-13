//! HTTP representations of a person's own model usage, broken down by space, bot, model, routine and day (rakazo
//! `packages/contracts/src/billing/usage.ts`).

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// The days a breakdown covers, the last of them today in the person's time zone.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub enum UsageRange {
  /// Today.
  #[serde(rename = "today")]
  Today,
  /// The last seven days.
  #[serde(rename = "7d")]
  Week,
  /// The last thirty days.
  #[serde(rename = "30d")]
  #[default]
  Month,
  /// Every day since the first call.
  #[serde(rename = "all")]
  All,
}

impl UsageRange {
  /// How many days the range covers, today included; `None` for all of them.
  #[must_use]
  pub fn days(self) -> Option<u16> {
    match self {
      Self::Today => Some(1),
      Self::Week => Some(7),
      Self::Month => Some(30),
      Self::All => None,
    }
  }
}

/// The selection a breakdown is narrowed to.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct UsageQuery {
  /// The days to cover; the last thirty when absent.
  #[serde(default)]
  pub range: UsageRange,
  /// One space the caller belongs to; every one of them when absent.
  pub space_id: Option<String>,
  /// One bot; every bot when absent.
  pub bot_id: Option<String>,
  /// One provider; every provider when absent.
  pub provider: Option<String>,
  /// One model; every model when absent.
  pub model: Option<String>,
}

/// The span one point of usage over time covers.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum UsageTimeUnit {
  /// One day.
  Day,
  /// One month.
  Month,
}

/// A provider and model, for the model selector.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModelOption {
  /// The provider's identifier.
  pub provider: String,
  /// The provider's model identifier.
  pub model: String,
}

/// A bot with usage in the range, for the bot selector.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBot {
  /// The bot's identifier.
  pub id: String,
  /// The bot's name; null for a deleted bot, whose name is not kept.
  pub name: Option<String>,
  /// The bot was deleted.
  pub deleted: bool,
  /// How many runs.
  pub runs: u64,
  /// Input tokens; null when a call did not report them.
  pub input_tokens: Option<u64>,
  /// Output tokens; null when a call did not report them.
  pub output_tokens: Option<u64>,
  /// Tokens in all; null when a call did not report them.
  pub total_tokens: Option<u64>,
  /// What it cost in US dollars; null when a call's cost is unknown.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// The totals of the selection.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageTotals {
  /// How many runs.
  pub runs: u64,
  /// Input tokens; null when a call did not report them.
  pub input_tokens: Option<u64>,
  /// Output tokens; null when a call did not report them.
  pub output_tokens: Option<u64>,
  /// Tokens in all; adds up only the calls that reported a count when `tokensPartial`.
  pub total_tokens: Option<u64>,
  /// What it cost in US dollars; null when a call's cost is unknown.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
  /// The token total adds up only the calls that reported a count; some did not.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tokens_partial: Option<bool>,
}

/// A model's share of the selection.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModel {
  /// The provider's identifier.
  pub provider: String,
  /// The provider's model identifier.
  pub model: String,
  /// Input tokens; null when a call did not report them.
  pub input_tokens: Option<u64>,
  /// Output tokens; null when a call did not report them.
  pub output_tokens: Option<u64>,
  /// Tokens in all; null when a call did not report them.
  pub total_tokens: Option<u64>,
  /// What it cost in US dollars; null when a call's cost is unknown.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
  /// Input read from the provider's cache; null when a call did not report it.
  pub cached_tokens: Option<u64>,
}

/// The selection's share started by one routine, or by none.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageRoutine {
  /// The routine's identifier; null for everything no routine started: chats, other work, and the runs of a deleted routine.
  pub id: Option<String>,
  /// The routine's name.
  pub name: Option<String>,
  /// The routine's bot, which tells two routines with one name apart.
  pub bot_name: Option<String>,
  /// How many runs.
  pub runs: u64,
  /// Input tokens; null when a call did not report them.
  pub input_tokens: Option<u64>,
  /// Output tokens; null when a call did not report them.
  pub output_tokens: Option<u64>,
  /// Tokens in all; null when a call did not report them.
  pub total_tokens: Option<u64>,
  /// What it cost in US dollars; null when a call's cost is unknown.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// The selection on one day or in one month.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePoint {
  /// The day, or the month's first day, in the person's time zone: YYYY-MM-DD.
  pub date: String,
  /// Input tokens; null when a call did not report them.
  pub input_tokens: Option<u64>,
  /// Output tokens; null when a call did not report them.
  pub output_tokens: Option<u64>,
  /// Tokens in all; null when a call did not report them.
  pub total_tokens: Option<u64>,
  /// What it cost in US dollars; null when a call's cost is unknown.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// A person's own usage in the range, narrowed to the selection.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBreakdown {
  /// The range covered.
  pub range: UsageRange,
  /// Each bot with usage in the range, whatever the bot and model selected, largest first.
  pub bots: Vec<UsageBot>,
  /// Every model used in the range, whatever the bot and model selected, largest first.
  pub model_options: Vec<UsageModelOption>,
  /// The selection's totals.
  pub totals: UsageTotals,
  /// The selection by model, largest first.
  pub models: Vec<UsageModel>,
  /// The selection by the routine that started each run, largest first, everything else last.
  pub routines: Vec<UsageRoutine>,
  /// What a point over time covers: a day, or a month for an all-time history longer than two months.
  pub over_time_unit: UsageTimeUnit,
  /// One point per day or month of the range, quiet ones included; empty without usage.
  pub over_time: Vec<UsagePoint>,
}
