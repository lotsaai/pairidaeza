//! What the approvals routes answer: how much bots ask before acting, the rules that decide single actions, the tools a rule can name,
//! and the spending limit with the payments that count against it.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, from_str};

/// How much bots ask before acting.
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
pub enum ApprovalMatchKind {
  /// A tool.
  #[prop(rename = "tool")]
  #[serde(rename = "tool")]
  Tool,
  /// An app.
  #[prop(rename = "connector")]
  #[serde(rename = "connector")]
  Connector,
  /// A site.
  #[prop(rename = "site")]
  #[serde(rename = "site")]
  Site,
  /// One action of a connection.
  #[prop(rename = "connection_tool")]
  #[serde(rename = "connection_tool")]
  ConnectionTool,
}

/// One of the caller's approval rules (`/api/v1/me/approvals/rules`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalRule {
  /// The rule's id.
  pub id: String,
  /// What it does.
  pub effect: ApprovalEffect,
  /// What its match value names.
  pub match_kind: ApprovalMatchKind,
  /// The tool, app, site or connection action.
  pub match_value: String,
  /// The effects a person can switch it to, in list order.
  pub effects: Vec<ApprovalEffect>,
  /// When it was made.
  pub created_at: String,
}

/// The approval mode and whether Auto has a model to judge with (`/api/v1/me/approvals/mode`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeSettings {
  /// How much bots ask.
  pub mode: ApprovalMode,
  /// An approval model is set.
  pub checker_available: bool,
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

/// The spending limit and what has been spent against it (`/api/v1/me/spending-limit`).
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

/// A payment a bot made (`/api/v1/me/spending-limit/payments`).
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
  /// When it was made, as an RFC 3339 timestamp.
  pub created_at: String,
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

/// The connection and action a connection tool rule names.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalConnectionTool {
  /// What the connection is called.
  pub connection_name: String,
  /// The action's path on the connection.
  pub path: String,
}

/// What a connection tool rule's value starts with.
const CONNECTION_TOOL_PREFIX: &str = "connection-tool:";

/// Decodes what the approvals routes answer, and the stored values of app and connection tool rules.
#[module]
pub struct ApprovalsDecoder;

#[module]
impl ApprovalsDecoder {
  /// The approval mode.
  pub fn mode(text: String) -> Result<ApprovalModeSettings, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The approval rules.
  pub fn rules(text: String) -> Result<Vec<ApprovalRule>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// A saved rule.
  pub fn rule(text: String) -> Result<ApprovalRule, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The tools a rule can name.
  pub fn tools(text: String) -> Result<Vec<String>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The spending limit and what was spent.
  pub fn spending(text: String) -> Result<SpendingStatus, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The latest payments.
  pub fn payments(text: String) -> Result<Vec<SpendingPayment>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The app and tool of an app tool rule's stored value (a JSON array whose second and third items are strings); none for any other value.
  pub fn app_tool(text: String) -> Option<ApprovalAppTool> {
    let Ok(Value::Array(parts)) = from_str(&text) else {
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

  /// The connection and action of a connection tool rule's value; none for a value that names none.
  pub fn connection_tool(value: String) -> Option<ApprovalConnectionTool> {
    from_str(value.strip_prefix(CONNECTION_TOOL_PREFIX)?).ok()
  }
}

#[cfg(test)]
mod tests {
  use super::{ApprovalAppTool, ApprovalConnectionTool, ApprovalsDecoder};

  #[test]
  fn reads_the_routes_answers_and_refuses_unknown_fields() {
    let rules = ApprovalsDecoder::rules(
      r#"[{"id":"r1","effect":"require_approval","matchKind":"connection_tool","matchValue":"x","effects":["require_approval","deny"],
        "createdAt":"2026-12-14T00:00:00Z"}]"#
        .into(),
    )
    .unwrap();
    assert_eq!(rules[0].effects.len(), 2);
    let spending =
      ApprovalsDecoder::spending(r#"{"limit":{"amount":5000,"currency":"eur","period":"none"},"spent":0,"shown":true}"#.into()).unwrap();
    assert_eq!(spending.limit.map(|limit| limit.amount), Some(5000));
    ApprovalsDecoder::mode(r#"{"mode":"auto","checkerAvailable":false,"enabled":true}"#.into()).unwrap_err();
  }

  #[test]
  fn reads_app_and_connection_tool_rules_and_refuses_other_values() {
    assert_eq!(
      ApprovalsDecoder::app_tool(r#"["x","gmail","send_email",1]"#.into()),
      Some(ApprovalAppTool {
        app: "gmail".into(),
        tool: "send_email".into()
      })
    );
    assert_eq!(ApprovalsDecoder::app_tool(r#"["x","gmail"]"#.into()), None);
    assert_eq!(ApprovalsDecoder::app_tool("not json".into()), None);
    assert_eq!(
      ApprovalsDecoder::connection_tool(r#"connection-tool:{"connectionId":"c","path":"tools.send","connectionName":"Mail"}"#.into()),
      Some(ApprovalConnectionTool {
        connection_name: "Mail".into(),
        path: "tools.send".into()
      })
    );
    assert_eq!(
      ApprovalsDecoder::connection_tool(r#"{"path":"p","connectionName":"Mail"}"#.into()),
      None
    );
  }
}
