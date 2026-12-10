//! HTTP representations of bot configuration and saved bots.

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

/// A hex colour (`#rgb` or `#rrggbb`) with an optional `::shape_N`, or any `image/*` base64 data URL.
static COLOR: Lazy<Regex> = lazy_regex!(
  r"^(?:#(?:\p{AHex}{3}|\p{AHex}{6})(?:::shape_[\p{Nd}&&\p{ASCII}]+)?|data:image/[[\p{Alphabetic}\p{Nd}.+\-]&&\p{ASCII}]+;base64,(?:[[\p{Alphabetic}\p{Nd}+/]&&\p{ASCII}]{4})*(?:[[\p{Alphabetic}\p{Nd}+/]&&\p{ASCII}]{2}==|[[\p{Alphabetic}\p{Nd}+/]&&\p{ASCII}]{3}=|[[\p{Alphabetic}\p{Nd}+/]&&\p{ASCII}]{4}))$"
);

/// Model provider, model identifier and, when the bot pins one, the caller's connection that runs it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSelection {
  /// Provider identifier.
  #[validate(length(min = 1, max = 80))]
  pub provider: String,
  /// Provider's model identifier.
  #[validate(length(min = 1, max = 200))]
  pub id: String,
  /// The connection that runs it; without one, the person's newest connection of the provider that offers the model.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 64))]
  pub credential_id: Option<String>,
}

/// Avatar collection.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum AvatarSet {
  /// Organic avatar collection.
  Organic,
  /// Pairidaeza avatar collection.
  Pairidaeza,
}

/// Computer assignment policy.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ComputerMode {
  /// Share the team's computer.
  #[default]
  Team,
  /// Use a dedicated computer.
  Dedicated,
}

/// Model reasoning level.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ThinkingLevel {
  /// Disable reasoning.
  Off,
  /// Minimal reasoning.
  Minimal,
  /// Low reasoning.
  Low,
  /// Medium reasoning.
  Medium,
  /// High reasoning.
  High,
  /// Extra-high reasoning.
  Xhigh,
  /// Maximum reasoning.
  Max,
}

/// Memory sharing policy.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MemoryScope {
  /// Keep memory isolated.
  Isolated,
  /// Share memory.
  Shared,
}

/// Reply delivery mode.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReplyMode {
  /// Reply in chat.
  #[default]
  Chat,
  /// Reply using messages.
  Messages,
}

fn enabled() -> bool {
  true
}

/// User-editable bot configuration.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotDefinition {
  /// Display name.
  #[validate(length(min = 1, max = 80))]
  pub name: String,
  /// Description.
  #[serde(default)]
  #[validate(length(max = 4000))]
  pub description: String,
  /// Prompt, preserved without trimming.
  #[serde(default)]
  #[validate(length(max = 20000))]
  pub instructions: String,
  /// Encoded color or image avatar.
  #[validate(length(max = 200000), regex(path = *COLOR))]
  pub color: String,
  /// Optional avatar collection.
  #[serde(default)]
  pub avatar_set: Option<AvatarSet>,
  /// Notify when work finishes.
  #[serde(default = "enabled")]
  pub notify_on_finish: bool,
  /// Computer assignment.
  #[serde(default)]
  pub computer_mode: ComputerMode,
  /// Selected model, or account default.
  #[serde(default)]
  #[validate(nested)]
  pub model: Option<ModelSelection>,
  /// Optional reasoning level.
  #[serde(default)]
  pub thinking_level: Option<ThinkingLevel>,
  /// Optional memory sharing policy.
  #[serde(default)]
  pub memory_scope: Option<MemoryScope>,
  /// Optional voice identifier.
  #[serde(default)]
  #[validate(length(max = 120))]
  pub voice_id: Option<String>,
  /// Speak replies automatically.
  #[serde(default)]
  pub auto_speak: bool,
  /// Enable ambient team chat.
  #[serde(default)]
  pub team_chat_ambient_enabled: bool,
  /// Team chat rules.
  #[serde(default)]
  #[validate(length(max = 4000))]
  pub team_chat_rules: String,
  /// Permit cross-space communication.
  #[serde(default = "enabled")]
  pub cross_space_communication: bool,
  /// Enable daily check-ins.
  #[serde(default = "enabled")]
  pub daily_check_ins: bool,
  /// Enable fleet management.
  #[serde(default = "enabled")]
  pub fleet_management: bool,
  /// Reply destination.
  #[serde(default)]
  pub reply_mode: ReplyMode,
  /// Disabled logical tool identifiers.
  #[serde(default)]
  #[validate(nested)]
  pub disabled_builtin_tools: Vec<ToolId>,
}

/// A new bot's configuration: the values the UI starts a new bot with, and every space's first bot.
impl Default for BotDefinition {
  fn default() -> Self {
    Self {
      name: "Assistant".into(),
      description: String::new(),
      instructions: String::new(),
      color: "#F5A03C".into(),
      avatar_set: None,
      notify_on_finish: true,
      computer_mode: ComputerMode::default(),
      model: None,
      thinking_level: None,
      memory_scope: None,
      voice_id: None,
      auto_speak: false,
      team_chat_ambient_enabled: false,
      team_chat_rules: String::new(),
      cross_space_communication: true,
      daily_check_ins: true,
      fleet_management: true,
      reply_mode: ReplyMode::default(),
      disabled_builtin_tools: Vec::new(),
    }
  }
}

impl BotDefinition {
  /// Normalize identifiers before validating a request, preserving prompt and description text.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
    if let Some(model) = &mut self.model {
      model.provider = model.provider.trim().to_owned();
      model.id = model.id.trim().to_owned();
    }
    for tool in &mut self.disabled_builtin_tools {
      tool.id = tool.id.trim().to_owned();
    }
    self.disabled_builtin_tools.sort_unstable();
    self.disabled_builtin_tools.dedup();
  }
}

/// A built-in tool's identifier.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, ToSchema, Validate)]
#[serde(transparent)]
pub struct ToolId {
  #[validate(length(min = 1, max = 64))]
  id: String,
}

/// Create a bot in an existing fixture space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateBot {
  /// Fixture space identifier.
  pub space_id: String,
  /// Optional same-space parent.
  #[serde(default)]
  pub parent_bot_id: Option<String>,
  /// User-editable bot configuration.
  #[validate(nested)]
  pub definition: BotDefinition,
}

/// Replace a bot configuration at its expected revision.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(deny_unknown_fields)]
pub struct SaveBot {
  /// Revision previously read.
  pub revision: u64,
  /// User-editable bot configuration.
  #[validate(nested)]
  pub definition: BotDefinition,
}

/// A persisted bot owned by an issuer and subject.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, utoipa::ToResponse)]
#[serde(rename_all = "camelCase")]
pub struct StoredBot {
  /// Server-generated identifier.
  pub id: String,
  /// Fixture workspace containing the bot.
  pub space_id: String,
  /// Optional parent relationship.
  pub parent_bot_id: Option<String>,
  /// The owner's default bot, which cannot be deleted.
  pub is_default: bool,
  /// Optimistic concurrency revision.
  pub revision: u64,
  /// Creation timestamp.
  pub created_at: String,
  /// Last update timestamp.
  pub updated_at: String,
  /// User-editable bot configuration.
  #[serde(flatten)]
  pub definition: BotDefinition,
}

#[cfg(test)]
mod tests {
  use super::{BotDefinition, CreateBot, SaveBot, StoredBot};
  use serde_json::json;
  use utoipa::PartialSchema;
  use validator::Validate;

  #[test]
  fn nested_requests_validate_and_normalize() {
    let mut request: CreateBot = serde_json::from_value(json!({
      "spaceId": "space",
      "definition": {
        "name": " Bot ", "color": "#abc::shape_12",
        "description": " description ", "instructions": " prompt \n",
        "model": {"provider": " provider ", "id": " model "},
        "disabledBuiltinTools": [" z ", "a", "z"]
      }
    }))
    .unwrap();
    request.definition.normalize();
    request.validate().unwrap();
    assert_eq!(request.definition.name, "Bot");
    assert_eq!(request.definition.description, " description ");
    assert_eq!(request.definition.instructions, " prompt \n");
    assert_eq!(request.definition.model.as_ref().unwrap().provider, "provider");
    assert_eq!(request.definition.model.as_ref().unwrap().id, "model");
    assert_eq!(
      serde_json::to_value(&request.definition.disabled_builtin_tools).unwrap(),
      json!(["a", "z"])
    );
    request.definition.model.as_mut().unwrap().id.clear();
    assert!(request.validate().is_err());
    let save = SaveBot {
      revision: 0,
      definition: request.definition,
    };
    assert!(save.validate().is_err());
  }

  #[test]
  fn validates_character_limits_and_avatars() {
    let mut definition: BotDefinition = serde_json::from_value(json!({
      "name": "😀".repeat(80), "color": "#aBc123"
    }))
    .unwrap();
    definition.validate().unwrap();
    definition.name.push('x');
    assert!(definition.validate().is_err());
    definition.name = "Bot".into();
    for (field, limit) in [
      ("description", 4000),
      ("instructions", 20000),
      ("teamChatRules", 4000),
      ("voiceId", 120),
    ] {
      let mut value = serde_json::to_value(&definition).unwrap();
      value[field] = json!("😀".repeat(limit));
      let valid: BotDefinition = serde_json::from_value(value.clone()).unwrap();
      assert!(valid.validate().is_ok(), "{field}");
      value[field] = json!(format!("{}x", "😀".repeat(limit)));
      let invalid: BotDefinition = serde_json::from_value(value).unwrap();
      assert!(invalid.validate().is_err(), "{field}");
    }
    definition.disabled_builtin_tools = serde_json::from_value(json!(["x".repeat(65)])).unwrap();
    assert!(definition.validate().is_err());
    definition.disabled_builtin_tools.clear();
    for color in [
      "#abc",
      "#123456::shape_0",
      "data:image/png;base64,YQ==",
      "data:image/jpeg;base64,YQ==",
      "data:image/webp;base64,YQ==",
      "data:image/gif;base64,YQ==",
      "data:image/svg+xml;base64,YQ==",
      "data:image/avif;base64,YQ==",
    ] {
      definition.color = color.into();
      assert!(definition.validate().is_ok(), "{color}");
    }
    for color in [
      "#abcd",
      "#abc::shape_",
      "#abc::shape_a",
      "data:text/plain;base64,YQ==",
      "data:image/png;base64,",
      "data:image/png;base64,***",
    ] {
      definition.color = color.into();
      assert!(definition.validate().is_err(), "{color}");
    }
    definition.color = format!("data:image/png;base64,{}", "YQ==".repeat(50_000));
    assert!(definition.validate().is_err());
  }

  #[test]
  fn requests_reject_unknown_fields_and_apply_defaults() {
    let request: CreateBot = serde_json::from_value(json!({
      "spaceId": "space", "definition": {"name": "Bot", "color": "blue"}
    }))
    .unwrap();
    assert_eq!(
      serde_json::to_value(request).unwrap(),
      json!({
        "spaceId": "space", "parentBotId": null,
        "definition": {
          "name": "Bot", "description": "", "instructions": "", "color": "blue",
          "avatarSet": null, "notifyOnFinish": true, "computerMode": "team", "model": null,
          "thinkingLevel": null, "memoryScope": null, "voiceId": null, "autoSpeak": false,
          "teamChatAmbientEnabled": false, "teamChatRules": "", "crossSpaceCommunication": true,
          "dailyCheckIns": true, "fleetManagement": true, "replyMode": "chat", "disabledBuiltinTools": []
        }
      })
    );
    serde_json::from_value::<CreateBot>(json!({
      "spaceId": "space", "definition": {"name": "Bot", "color": "blue"}, "unknown": true
    }))
    .unwrap_err();
    serde_json::from_value::<SaveBot>(json!({
      "revision": 1, "definition": {"name": "Bot", "color": "blue", "unknown": true}
    }))
    .unwrap_err();
    serde_json::from_value::<BotDefinition>(json!({
      "name": "Bot", "color": "blue", "model": {"provider": "p", "id": "m", "unknown": true}
    }))
    .unwrap_err();
  }

  #[test]
  fn stored_bot_round_trips_flat_nondefault_fields() {
    let value = json!({
      "id": "bot", "spaceId": "space", "parentBotId": "parent", "isDefault": true, "revision": 9,
      "createdAt": "2025-01-01T00:00:00Z", "updatedAt": "2025-01-02T00:00:00Z",
      "name": "Assistant", "description": "description", "instructions": " prompt ",
      "color": "#abcdef", "avatarSet": "pairidaeza", "notifyOnFinish": false,
      "computerMode": "dedicated", "model": {"provider": "provider", "id": "model"},
      "thinkingLevel": "xhigh", "memoryScope": "shared", "voiceId": "voice",
      "autoSpeak": true, "teamChatAmbientEnabled": true, "teamChatRules": "rules",
      "crossSpaceCommunication": false, "dailyCheckIns": false, "fleetManagement": false,
      "replyMode": "messages", "disabledBuiltinTools": ["tool"]
    });
    let bot: StoredBot = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(bot).unwrap(), value);
  }

  #[test]
  fn request_schema_disallows_unknown_properties() {
    let request = serde_json::to_value(CreateBot::schema()).unwrap();
    let definition = serde_json::to_value(BotDefinition::schema()).unwrap();
    assert_eq!(request["additionalProperties"], false);
    assert_eq!(definition["additionalProperties"], false);
    assert!(request["properties"]["spaceId"].is_object());
    assert!(request["required"].as_array().unwrap().contains(&json!("definition")));
    assert!(definition["properties"]["notifyOnFinish"].is_object());
    assert!(definition["required"].as_array().unwrap().contains(&json!("name")));
    assert!(!definition["required"].as_array().unwrap().contains(&json!("notifyOnFinish")));
  }

  #[test]
  fn a_stored_minimal_definition_takes_the_default_values() {
    let stored: BotDefinition = serde_json::from_value(json!({"name": "Bot", "color": "#123456"})).unwrap();
    assert_eq!(
      stored,
      BotDefinition {
        name: "Bot".into(),
        color: "#123456".into(),
        ..BotDefinition::default()
      }
    );
  }

  #[test]
  fn the_default_definition_round_trips() {
    let value = serde_json::to_value(BotDefinition::default()).unwrap();
    assert_eq!(serde_json::from_value::<BotDefinition>(value).unwrap(), BotDefinition::default());
  }
}
