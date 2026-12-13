//! What the usage route answers: the caller's own model usage over a range, narrowed to a selection.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// The days a breakdown covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum UsageRange {
  /// Today.
  #[prop(rename = "today")]
  #[serde(rename = "today")]
  Today,
  /// The last seven days.
  #[prop(rename = "7d")]
  #[serde(rename = "7d")]
  Week,
  /// The last thirty days.
  #[prop(rename = "30d")]
  #[serde(rename = "30d")]
  Month,
  /// Every day since the first call.
  #[prop(rename = "all")]
  #[serde(rename = "all")]
  All,
}

/// The span one point of usage over time covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UsageTimeUnit {
  /// One day.
  Day,
  /// One month.
  Month,
}

/// A provider and model usage can be narrowed to.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModelOption {
  /// The provider's id.
  pub provider: String,
  /// The model's id.
  pub model: String,
}

/// A bot with usage in the range.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBot {
  /// The bot's id.
  pub id: String,
  /// The bot's name; none for a deleted bot.
  pub name: Option<String>,
  /// The bot was deleted.
  pub deleted: bool,
  /// How many runs.
  pub runs: u64,
  /// Tokens read.
  pub input_tokens: Option<u64>,
  /// Tokens written.
  pub output_tokens: Option<u64>,
  /// Tokens in all.
  pub total_tokens: Option<u64>,
  /// What it cost, in US dollars.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// The totals of the selection.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageTotals {
  /// How many runs.
  pub runs: u64,
  /// Tokens read.
  pub input_tokens: Option<u64>,
  /// Tokens written.
  pub output_tokens: Option<u64>,
  /// Tokens in all.
  pub total_tokens: Option<u64>,
  /// What it cost, in US dollars.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
  /// The token total leaves out calls that reported no count.
  #[serde(default)]
  pub tokens_partial: Option<bool>,
}

/// A model's usage.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModel {
  /// The provider's id.
  pub provider: String,
  /// The model's id.
  pub model: String,
  /// Tokens read.
  pub input_tokens: Option<u64>,
  /// Tokens written.
  pub output_tokens: Option<u64>,
  /// Tokens in all.
  pub total_tokens: Option<u64>,
  /// What it cost, in US dollars.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
  /// Tokens read from the provider's cache.
  pub cached_tokens: Option<u64>,
}

/// A routine's usage, or everything no routine started.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageRoutine {
  /// The routine's id; none for everything else.
  pub id: Option<String>,
  /// The routine's name.
  pub name: Option<String>,
  /// The bot it belongs to.
  pub bot_name: Option<String>,
  /// How many runs.
  pub runs: u64,
  /// Tokens read.
  pub input_tokens: Option<u64>,
  /// Tokens written.
  pub output_tokens: Option<u64>,
  /// Tokens in all.
  pub total_tokens: Option<u64>,
  /// What it cost, in US dollars.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// Usage on one day or in one month.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePoint {
  /// The day, or the month's first day, as YYYY-MM-DD.
  pub date: String,
  /// Tokens read.
  pub input_tokens: Option<u64>,
  /// Tokens written.
  pub output_tokens: Option<u64>,
  /// Tokens in all.
  pub total_tokens: Option<u64>,
  /// What it cost, in US dollars.
  pub cost_usd: Option<f64>,
  /// How many model calls.
  pub model_calls: u64,
}

/// The caller's usage in a range, narrowed to a selection.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBreakdown {
  /// The range covered.
  pub range: UsageRange,
  /// The bots with usage in the range, for the bot filter.
  pub bots: Vec<UsageBot>,
  /// The models used in the range, for the model filter.
  pub model_options: Vec<UsageModelOption>,
  /// The totals.
  pub totals: UsageTotals,
  /// Usage by model.
  pub models: Vec<UsageModel>,
  /// Usage by routine.
  pub routines: Vec<UsageRoutine>,
  /// What a point of usage over time covers.
  pub over_time_unit: UsageTimeUnit,
  /// Usage over time.
  pub over_time: Vec<UsagePoint>,
}

/// Decodes what the usage route answers.
#[module]
pub struct UsageDecoder;

#[module]
impl UsageDecoder {
  /// The breakdown in `text`.
  pub fn breakdown(text: String) -> Result<UsageBreakdown, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{UsageDecoder, UsageRange, UsageTimeUnit};

  #[test]
  fn breakdown_reads_the_route_answer() {
    let breakdown = UsageDecoder::breakdown(
      r#"{"range":"7d","bots":[{"id":"b","name":null,"deleted":true,"runs":1,"inputTokens":3,"outputTokens":2,"totalTokens":5,
        "costUsd":null,"modelCalls":1}],"modelOptions":[{"provider":"p","model":"m"}],"totals":{"runs":1,"inputTokens":3,
        "outputTokens":2,"totalTokens":5,"costUsd":null,"modelCalls":1,"tokensPartial":false},"models":[],"routines":[],
        "overTimeUnit":"day","overTime":[]}"#
        .into(),
    )
    .unwrap();
    assert_eq!(breakdown.range, UsageRange::Week);
    assert_eq!(breakdown.over_time_unit, UsageTimeUnit::Day);
    assert_eq!(breakdown.bots[0].name, None);
    UsageDecoder::breakdown("{}".into()).unwrap_err();
  }
}
