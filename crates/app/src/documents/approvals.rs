//! The `approvals` namespace document: when bots ask before acting, the rules, and the spending limit.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::record::StringRecord;

/// When bots ask before acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalMode {
  /// Ask only before purchases and the first use of the computer.
  Never,
  /// A model approves routine actions and asks about the rest.
  Auto,
  /// Ask before sending, spending or changing anything.
  Ask,
}

/// What a rule does to an action it matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ApprovalEffect {
  /// Run without asking.
  #[prop(rename = "always_allow")]
  #[serde(rename = "always_allow")]
  AlwaysAllow,
  /// Ask every time.
  #[prop(rename = "require_approval")]
  #[serde(rename = "require_approval")]
  RequireApproval,
  /// Refuse.
  #[prop(rename = "deny")]
  #[serde(rename = "deny")]
  Deny,
}

/// What a rule's match value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalMatchKind {
  /// A tool.
  Tool,
  /// A site.
  Site,
  /// An older category.
  Category,
}

/// A rule naming a tool, a site or (older) a category.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalRule {
  /// What the rule does.
  pub effect: ApprovalEffect,
  /// What the match value names.
  pub match_kind: ApprovalMatchKind,
  /// The tool, site or category.
  pub match_value: String,
}

/// A currency a limit can be set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpendingCurrency {
  /// US dollars.
  Usd,
  /// Euros.
  Eur,
  /// Pounds sterling.
  Gbp,
  /// Israeli shekels.
  Ils,
}

/// How often a spending limit resets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpendingPeriod {
  /// Every day.
  Day,
  /// Every week.
  Week,
  /// Every month.
  Month,
  /// Never; the limit is a total.
  None,
}

/// How much bots may spend, and when it resets.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingLimit {
  /// The amount, in minor units.
  pub amount: u64,
  /// The currency.
  pub currency: SpendingCurrency,
  /// How often it resets.
  pub period: SpendingPeriod,
}

/// The spending limit and what has been spent against it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingStatus {
  /// The limit, if one is set.
  pub limit: Option<SpendingLimit>,
  /// What has been spent in the period, in minor units.
  pub spent: u64,
  /// The spending section is shown.
  pub shown: bool,
}

/// A payment a bot made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingPayment {
  /// The payment's id.
  pub id: String,
  /// The site paid.
  pub site: String,
  /// The amount, in minor units.
  pub amount: u64,
  /// The currency's code.
  pub currency: String,
  /// The bot that paid.
  pub bot_name: Option<String>,
  /// When it was made, as an ISO timestamp.
  pub created_at: String,
}

/// Everything the Approvals settings page shows and saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalsState {
  /// When bots ask.
  pub mode: ApprovalMode,
  /// A model is available to approve routine actions.
  pub checker_available: bool,
  /// The rules.
  pub rules: Vec<ApprovalRule>,
  /// The built-in tools a rule can name.
  pub tools: Vec<String>,
  /// The tools a person approves every time, so they cannot be allowed.
  pub explicit_approval: StringRecord<bool>,
  /// The spending limit.
  pub spending: SpendingStatus,
  /// The payments bots made.
  pub payments: Vec<SpendingPayment>,
}

/// The `approvals` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalsDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: ApprovalsState,
}

/// The app and the tool an app tool rule names.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalAppTool {
  /// The app's name.
  pub app: String,
  /// The tool's name.
  pub tool: String,
}

/// Decodes the approvals document a save answers with, and the stored tool rules.
#[module]
pub struct ApprovalsDecoder;

#[module]
impl ApprovalsDecoder {
  /// The approvals document in `text`.
  pub fn decode(text: String) -> Result<ApprovalsDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// The app and tool of an app tool rule's stored value (a JSON array whose second and third items are strings); none for any other value.
  pub fn app_tool(text: String) -> Option<ApprovalAppTool> {
    let Ok(Value::Array(parts)) = serde_json::from_str(&text) else {
      return None;
    };
    match (parts.get(1), parts.get(2)) {
      (Some(Value::String(app)), Some(Value::String(tool))) => Some(ApprovalAppTool {
        app: app.clone(),
        tool: tool.clone(),
      }),
      _ => None,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::{ApprovalAppTool, ApprovalsDecoder, ApprovalsState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/approvals.json");

  #[test]
  fn fixture_round_trips() {
    let state: ApprovalsState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = ApprovalsDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    ApprovalsDecoder::decode("{}".into()).unwrap_err();
  }

  #[test]
  fn reads_app_tool_rules_and_refuses_other_values() {
    assert_eq!(
      ApprovalsDecoder::app_tool(r#"["x","gmail","send_email",1]"#.into()),
      Some(ApprovalAppTool {
        app: "gmail".into(),
        tool: "send_email".into()
      })
    );
    assert_eq!(ApprovalsDecoder::app_tool(r#"["x","gmail"]"#.into()), None);
    assert_eq!(ApprovalsDecoder::app_tool(r#"["x",1,"b"]"#.into()), None);
    assert_eq!(ApprovalsDecoder::app_tool("not json".into()), None);
  }
}
