//! HTTP representations of how much a person's bots ask before acting, the rules that decide single actions, and how much the bots may
//! spend.

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

/// The built-in tools a rule can name (rakazo `BUILTIN_TOOL_NAMES`).
pub const BUILTIN_TOOL_NAMES: [&str; 118] = [
  "computer_observe",
  "computer_act",
  "browser_navigate",
  "browser_snapshot",
  "browser_act",
  "list_files",
  "read_file",
  "write_file",
  "attach_file",
  "shell",
  "user_computer_list",
  "user_computer_shell",
  "user_computer_observe",
  "user_computer_act",
  "open_path",
  "launch_app",
  "request_takeover",
  "ask_user",
  "connect_app",
  "message_user",
  "request_secret",
  "generate_secret",
  "list_secrets",
  "secret_request",
  "forget_secret",
  "render_plot",
  "show_products",
  "save_page",
  "generate_image",
  "generate_video",
  "add_mcp_server",
  "remove_mcp_server",
  "remember",
  "read_memory_archive",
  "delete_shared_memory",
  "suggest_team_learning",
  "web_search",
  "web_fetch",
  "service_call",
  "cloud_agent_launch",
  "cloud_agent_status",
  "cloud_agent_reply",
  "cloud_agent_cancel",
  "request_purchase",
  "purchase_status",
  "paid_request",
  "connect_credential_proxy",
  "search_history",
  "read_history",
  "read_meeting_transcript",
  "broadcast_team_chat_reply",
  "get_team_chat_message_link",
  "delete_team_chat_message",
  "list_calendars",
  "list_calendar_events",
  "create_calendar_event",
  "list_reminders",
  "create_reminder",
  "complete_reminder",
  "phone_app_usage",
  "read_usage",
  "read_email",
  "delete_email",
  "claim_email_address",
  "send_email",
  "save_memory",
  "recall_memory",
  "forget_memory",
  "reflect_memory",
  "task_catalog",
  "scratchpad_list",
  "scratchpad_add",
  "scratchpad_update",
  "scratchpad_complete",
  "scratchpad_remove",
  "board_tickets",
  "ticket_get",
  "ticket_create",
  "ticket_update",
  "ticket_comment",
  "collections",
  "save_collection",
  "workspace_calendar",
  "schedule_create",
  "schedule_list",
  "schedule_events",
  "schedule_update",
  "schedule_cancel",
  "routine_items",
  "end_call",
  "call_user",
  "place_call",
  "read_phone_call",
  "skill_read",
  "skill_create",
  "skill_update",
  "skill_delete",
  "run_subagent",
  "create_space",
  "spawn_bot",
  "update_bot",
  "list_fleet",
  "create_group",
  "update_group",
  "organize_bot",
  "set_child_instructions",
  "set_child_bot_model",
  "create_child_routine",
  "archive_bot",
  "message_bot",
  "handoff_to_bot",
  "post_to_group",
  "update_preferences",
  "suggest_approval_rule",
  "feedback",
  "connect_agent",
  "respond_agent_connection",
  "message_agent",
];

/// Tools that change a security boundary: a person approves them every time, so no rule allows them (rakazo
/// `EXPLICIT_APPROVAL_BUILTIN_TOOLS`).
const EXPLICIT_APPROVAL_TOOLS: [&str; 5] = [
  "claim_email_address",
  "place_call",
  "respond_agent_connection",
  "set_child_instructions",
  "suggest_approval_rule",
];

/// The names an MCP server's continuation goes by, which a standing rule never covers (rakazo `MCP_CONTINUATION_RULE_NAME`).
static MCP_CONTINUATION: Lazy<Regex> = lazy_regex!(
  r"^(?:resume|installed\.resume(?:\.\d+)?|(?:installed\.)?installed__[^.]+__resume(?:\.\d+)?|(?:mcp\.)?mcp__[^.]+__resume(?:\.\d+)?)$"
);

/// What a connection tool rule's value starts with (rakazo `CONNECTION_TOOL_PREFIX`).
const CONNECTION_TOOL_PREFIX: &str = "connection-tool:";

/// Control and format characters, which a connection tool's path never holds.
static CONTROL_OR_FORMAT: Lazy<Regex> = lazy_regex!(r"[\p{Cc}\p{Cf}]");

/// The most a spending limit can be set to, in minor units (rakazo `MAX_SPENDING_LIMIT`).
pub const MAX_SPENDING_LIMIT: u64 = 100_000_000;

/// How many of the latest payments the payments list holds.
pub const RECENT_PAYMENTS_MAX: i32 = 50;

/// Whether a standing rule may allow the tool `name`: not one a person approves every time, nor an MCP server's continuation (rakazo
/// `toolAllowsStandingApproval`).
#[must_use]
pub fn tool_allows_standing_approval(name: &str) -> bool {
  let name = name.trim().to_lowercase();
  !EXPLICIT_APPROVAL_TOOLS.contains(&name.as_str()) && !MCP_CONTINUATION.is_match(&name)
}

/// How much a person's bots ask before acting.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalMode {
  /// Ask only before purchases and the first use of the computer; only blocks apply.
  Never,
  /// The approval model passes routine actions and asks about the rest.
  Auto,
  /// Ask before sending, spending or changing anything.
  Ask,
}

/// What a rule does to an action it matches.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalEffect {
  /// Runs without asking.
  AlwaysAllow,
  /// Asks every time.
  RequireApproval,
  /// Refuses.
  Deny,
}

impl ApprovalEffect {
  /// Every effect, in the order rule lists group by: what goes through, what asks, what is refused.
  pub const ALL: [Self; 3] = [Self::AlwaysAllow, Self::RequireApproval, Self::Deny];
}

/// What a rule's match value names.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMatchKind {
  /// A tool, by name.
  Tool,
  /// An app, by its slug.
  Connector,
  /// A site, by host, or `*` for every site.
  Site,
  /// One action of a connection: `connection-tool:` and its connection, path and name as JSON.
  ConnectionTool,
}

/// The connection, path and name a connection tool rule names (rakazo `ScopedBatchAction`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionToolTarget {
  /// The connection.
  pub connection_id: String,
  /// The connection's revision the action was approved on.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub connection_revision: Option<u32>,
  /// The action's path on the connection.
  pub path: String,
  /// What the connection is called.
  pub connection_name: String,
}

impl ConnectionToolTarget {
  /// The target a connection tool rule's `value` names, when it names one (rakazo `parseConnectionToolRuleValue`).
  #[must_use]
  pub fn parse(value: &str) -> Option<Self> {
    let target: Self = serde_json::from_str(value.strip_prefix(CONNECTION_TOOL_PREFIX)?).ok()?;
    let id = target.connection_id.chars().count();
    let path = target.path.chars().count();
    let name = target.connection_name.chars().count();
    let valid = (1..=128).contains(&id)
      && !target.connection_id.contains('\0')
      && (1..=512).contains(&path)
      && !CONTROL_OR_FORMAT.is_match(&target.path)
      && (1..=160).contains(&name);
    valid.then_some(target)
  }
}

/// What a rule of `kind` with `value` matches within its kind, so a match has one rule: a connection tool's connection and path as they
/// are, anything else ignoring case (rakazo `approvalRuleTargetKey`).
#[must_use]
pub fn approval_rule_key(kind: ApprovalMatchKind, value: &str) -> String {
  if kind == ApprovalMatchKind::ConnectionTool
    && let Some(target) = ConnectionToolTarget::parse(value)
  {
    return serde_json::json!([target.connection_id, target.path]).to_string();
  }
  value.to_lowercase()
}

/// The effects a person can switch a rule to: a tool a person approves every time cannot be allowed, though it can still be blocked
/// (rakazo `approvalRuleEffectChoices`).
#[must_use]
pub fn approval_rule_effects(kind: ApprovalMatchKind, value: &str) -> Vec<ApprovalEffect> {
  ApprovalEffect::ALL
    .into_iter()
    .filter(|effect| *effect != ApprovalEffect::AlwaysAllow || kind != ApprovalMatchKind::Tool || tool_allows_standing_approval(value))
    .collect()
}

/// One of a person's approval rules.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalRule {
  /// Rule identifier.
  pub id: String,
  /// What it does.
  pub effect: ApprovalEffect,
  /// What its match value names.
  pub match_kind: ApprovalMatchKind,
  /// The tool, app, site or connection action it matches.
  pub match_value: String,
  /// The effects a person can switch it to, in list order.
  pub effects: Vec<ApprovalEffect>,
  /// When it was made, RFC 3339.
  pub created_at: String,
}

/// A rule to save in place of any rule on the same match.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "rule_target", skip_on_field_errors = false))]
pub struct SaveApprovalRule {
  /// What it does.
  pub effect: ApprovalEffect,
  /// What its match value names.
  pub match_kind: ApprovalMatchKind,
  /// The tool, app, site or connection action it matches, trimmed.
  #[validate(length(min = 1))]
  pub match_value: String,
}

impl SaveApprovalRule {
  /// Trims the match value before validation.
  pub fn normalize(&mut self) {
    self.match_value = self.match_value.trim().to_owned();
  }
}

/// A connection tool rule names a connection's action, and no rule always allows a tool a person approves every time.
fn rule_target(request: &SaveApprovalRule) -> Result<(), ValidationError> {
  match request.match_kind {
    ApprovalMatchKind::ConnectionTool if ConnectionToolTarget::parse(&request.match_value).is_none() => {
      Err(ValidationError::new("connection_tool"))
    }
    ApprovalMatchKind::Tool if request.effect == ApprovalEffect::AlwaysAllow && !tool_allows_standing_approval(&request.match_value) => {
      Err(ValidationError::new("explicit_approval"))
    }
    _ => Ok(()),
  }
}

/// The mode of a copy of a person's approvals, and whether Auto has a model to judge with.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeSettings {
  /// How much the bots ask.
  pub mode: ApprovalMode,
  /// An approval model is set where the copy applies, so Auto can judge.
  pub checker_available: bool,
}

/// A new approval mode.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetApprovalMode {
  /// How much the bots ask.
  pub mode: ApprovalMode,
}

/// Whether a space replaces the caller's account approvals with its own.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceApprovals {
  /// The space uses its own mode and rules for the caller.
  pub overridden: bool,
}

/// A currency a spending limit can be set in (rakazo `SPENDING_CURRENCIES`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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

/// When spending starts again from zero; `none` counts from when the limit was set.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum SpendingPeriod {
  /// Every day.
  Day,
  /// Every week, from Monday.
  Week,
  /// Every month.
  Month,
  /// Never.
  None,
}

/// The most a person's bots may spend in a period, across every bot and space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingLimit {
  /// The amount in minor units, at most 100,000,000.
  #[validate(range(min = 1, max = MAX_SPENDING_LIMIT))]
  pub amount: u64,
  /// Its currency.
  pub currency: SpendingCurrency,
  /// When it resets.
  pub period: SpendingPeriod,
}

/// A new spending limit, or none to remove it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSpendingLimit {
  /// The limit, or null.
  #[validate(nested)]
  pub limit: Option<SpendingLimit>,
}

/// The spending limit and what counts against it now.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingStatus {
  /// The limit, or null.
  pub limit: Option<SpendingLimit>,
  /// Spent in the limit's current period, in its currency; 0 without a limit.
  pub spent: u64,
  /// The setting is relevant yet: a limit is set, or a bot has paid.
  pub shown: bool,
}

/// A payment a person's bot made with their approval.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpendingPayment {
  /// Payment identifier.
  pub id: String,
  /// The checkout's host.
  pub site: String,
  /// The amount in minor units.
  pub amount: u64,
  /// Its currency's code.
  pub currency: String,
  /// The bot's name; null once the bot is gone or out of the person's reach.
  pub bot_name: Option<String>,
  /// When it was made, RFC 3339.
  pub created_at: String,
}

#[cfg(test)]
mod tests {
  use serde_json::json;
  use validator::Validate;

  use super::{
    ApprovalEffect, ApprovalMatchKind, SaveApprovalRule, SetSpendingLimit, approval_rule_effects, approval_rule_key,
    tool_allows_standing_approval,
  };

  fn rule(effect: &str, kind: &str, value: &str) -> SaveApprovalRule {
    let mut rule: SaveApprovalRule = serde_json::from_value(json!({ "effect": effect, "matchKind": kind, "matchValue": value })).unwrap();
    rule.normalize();
    rule
  }

  #[test]
  fn tools_approved_every_time_and_continuations_take_no_standing_rule() {
    for name in [
      "claim_email_address",
      " Place_Call ",
      "resume",
      "mcp__github__resume.2",
      "installed__x__resume",
    ] {
      assert!(!tool_allows_standing_approval(name), "{name}");
    }
    assert!(tool_allows_standing_approval("send_email"));
    assert_eq!(
      approval_rule_effects(ApprovalMatchKind::Tool, "set_child_instructions"),
      [ApprovalEffect::RequireApproval, ApprovalEffect::Deny]
    );
    assert_eq!(approval_rule_effects(ApprovalMatchKind::Site, "resume"), ApprovalEffect::ALL);
    rule("always_allow", "tool", "claim_email_address").validate().unwrap_err();
    rule("deny", "tool", "claim_email_address").validate().unwrap();
  }

  #[test]
  fn a_match_ignores_case_except_a_connection_actions_path() {
    assert_eq!(approval_rule_key(ApprovalMatchKind::Site, "Example.COM"), "example.com");
    let value = r#"connection-tool:{"connectionId":"c1","path":"tools.sendMail","connectionName":"Mail"}"#;
    assert_eq!(
      approval_rule_key(ApprovalMatchKind::ConnectionTool, value),
      r#"["c1","tools.sendMail"]"#
    );
    rule("deny", "connection_tool", value).validate().unwrap();
    for bad in [
      "connection-tool:{}",
      r#"{"connectionId":"c1","path":"p","connectionName":"Mail"}"#,
      "connection-tool:{\"connectionId\":\"c1\",\"path\":\"a\u{200b}b\",\"connectionName\":\"Mail\"}",
    ] {
      rule("deny", "connection_tool", bad).validate().unwrap_err();
    }
    rule("deny", "site", "   ").validate().unwrap_err();
  }

  #[test]
  fn a_limit_is_positive_and_at_most_the_largest() {
    let limit = |amount: u64| -> SetSpendingLimit {
      serde_json::from_value(json!({ "limit": { "amount": amount, "currency": "usd", "period": "month" } })).unwrap()
    };
    limit(1).validate().unwrap();
    limit(100_000_000).validate().unwrap();
    limit(0).validate().unwrap_err();
    limit(100_000_001).validate().unwrap_err();
    let removed: SetSpendingLimit = serde_json::from_value(json!({ "limit": null })).unwrap();
    removed.validate().unwrap();
  }
}
