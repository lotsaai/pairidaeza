//! The `usage` namespace document: the plans' allowances, the credit balance and the usage breakdown. Read only.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// The span an allowance is counted over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UsagePeriod {
  /// The current session.
  Session,
  /// The current week.
  Week,
  /// The current month.
  Month,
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

/// How much of an allowance is used and when it resets.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageWindow {
  /// What the allowance is counted over.
  pub period: UsagePeriod,
  /// The share used, in percent.
  pub used_percent: f64,
  /// Hours until it resets.
  pub resets_in_hours: f64,
}

/// A subscription and its allowances.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePlan {
  /// The model connection's id.
  pub credential_id: String,
  /// The subscription's name.
  pub name: String,
  /// What tells this connection from another of the same name.
  pub label: String,
  /// The allowances.
  pub windows: Vec<UsageWindow>,
}

/// The media allowance left.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageMedia {
  /// What is left, in cents.
  pub left_cents: u64,
  /// The allowance, in cents.
  pub limit_cents: u64,
}

/// A model the catalog knows, for its label.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageCatalogEntry {
  /// The provider's id.
  pub provider: String,
  /// The model's id.
  pub id: String,
  /// The model's name.
  pub label: String,
  /// The provider's name.
  pub provider_name: Option<String>,
}

/// A provider and model usage can be filtered to.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageModelOption {
  /// The provider's id.
  pub provider: String,
  /// The model's id.
  pub model: String,
}

/// A bot's usage.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBot {
  /// The bot's id.
  pub id: String,
  /// The bot's name.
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

/// The totals of a breakdown.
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
  /// Some runs did not report tokens.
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

/// A routine's usage.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageRoutine {
  /// The routine's id.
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

/// Usage in one day or month.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsagePoint {
  /// The day or month, as an ISO date.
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

/// Usage over everything, broken down.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageBreakdown {
  /// The bots, for the filter.
  pub bots: Vec<UsageBot>,
  /// The models, for the filter.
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

/// Usage narrowed by the page's filters.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageFiltered {
  /// The totals.
  pub totals: UsageTotals,
  /// Usage by model.
  pub models: Vec<UsageModel>,
  /// Usage by routine.
  pub routines: Vec<UsageRoutine>,
  /// Usage over time.
  pub over_time: Vec<UsagePoint>,
}

/// Everything the Usage settings page shows.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageState {
  /// Each subscription's allowances.
  pub plans: Vec<UsagePlan>,
  /// The credit balance, in US dollars.
  pub credits_usd: Option<f64>,
  /// The media allowance.
  pub media: Option<UsageMedia>,
  /// The models the catalog knows.
  pub catalog: Vec<UsageCatalogEntry>,
  /// Usage over everything.
  pub breakdown: UsageBreakdown,
  /// Usage by month.
  pub monthly_over_time: Vec<UsagePoint>,
  /// Usage narrowed by the filters.
  pub filtered: UsageFiltered,
}

/// The `usage` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: UsageState,
}

/// Decodes the usage document.
#[module]
pub struct UsageDecoder;

#[module]
impl UsageDecoder {
  /// The usage document in `text`.
  pub fn decode(text: String) -> Result<UsageDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{UsageDecoder, UsageState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/usage.json");

  #[test]
  fn fixture_round_trips() {
    let state: UsageState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = UsageDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    UsageDecoder::decode("{}".into()).unwrap_err();
  }
}
