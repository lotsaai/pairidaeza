//! Durable, runtime-independent bot configuration.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Validation failure at the bot definition boundary.
#[derive(Debug, thiserror::Error)]
#[error("invalid bot field: {0}")]
pub struct Error(pub &'static str);
/// Bot validation result.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Model provider and model identifier.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSelection {
  /// Provider identifier.
  pub provider: String,
  /// Provider's model identifier.
  pub id: String,
}

/// Avatar collection.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AvatarSet {
  Organic,
  Pairidaeza,
}
/// Computer assignment policy.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ComputerMode {
  #[default]
  Team,
  Dedicated,
}
/// Model reasoning level.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ThinkingLevel {
  Off,
  Minimal,
  Low,
  Medium,
  High,
  Xhigh,
  Max,
}
/// Memory sharing policy.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MemoryScope {
  Isolated,
  Shared,
}
/// Reply delivery mode.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReplyMode {
  #[default]
  Chat,
  Messages,
}

fn enabled() -> bool {
  true
}

/// User-editable bot configuration, independent of execution and storage.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotDefinition {
  /// Display name.
  pub name: String,
  /// Description.
  #[serde(default)]
  pub description: String,
  /// Prompt, preserved without trimming.
  #[serde(default)]
  pub instructions: String,
  /// Encoded color or image avatar.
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
  pub model: Option<ModelSelection>,
  /// Optional reasoning level.
  #[serde(default)]
  pub thinking_level: Option<ThinkingLevel>,
  /// Optional memory sharing policy.
  #[serde(default)]
  pub memory_scope: Option<MemoryScope>,
  /// Optional voice identifier.
  #[serde(default)]
  pub voice_id: Option<String>,
  /// Speak replies automatically.
  #[serde(default)]
  pub auto_speak: bool,
  /// Enable ambient team chat.
  #[serde(default)]
  pub team_chat_ambient_enabled: bool,
  /// Team chat rules.
  #[serde(default)]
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
  pub disabled_builtin_tools: Vec<String>,
}

impl BotDefinition {
  /// Normalizes identifiers and validates user-provided configuration.
  ///
  /// # Errors
  /// Returns the invalid field if a value violates its boundary constraints.
  pub fn validate(mut self) -> Result<Self> {
    fn length(value: &str, max: usize) -> bool {
      value.encode_utf16().count() <= max
    }
    fn identifier(value: &mut String, max: usize, field: &'static str) -> Result<()> {
      let start = value.len() - value.trim_start().len();
      let trimmed_len = value.trim().len();
      drop(value.drain(..start));
      value.truncate(trimmed_len);
      if value.is_empty() || !length(value, max) {
        return Err(Error(field));
      }
      Ok(())
    }
    identifier(&mut self.name, 80, "name")?;
    if !length(&self.description, 4000) {
      return Err(Error("description"));
    }
    if !length(&self.instructions, 20000) {
      return Err(Error("instructions"));
    }
    if !length(&self.team_chat_rules, 4000) {
      return Err(Error("teamChatRules"));
    }
    if self.voice_id.as_ref().is_some_and(|v| !length(v, 120)) {
      return Err(Error("voiceId"));
    }
    if self.color.len() > 200_000 {
      return Err(Error("color"));
    }
    let (color, shape) = self
      .color
      .split_once("::")
      .map_or((self.color.as_str(), None), |(color, shape)| (color, Some(shape)));
    let hex = color
      .strip_prefix('#')
      .is_some_and(|v| matches!(v.len(), 3 | 6) && v.bytes().all(|c| c.is_ascii_hexdigit()));
    let shape_valid = shape.is_none_or(|s| {
      s.strip_prefix("shape_")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    });
    let image = [
      "data:image/png;base64,",
      "data:image/jpeg;base64,",
      "data:image/webp;base64,",
      "data:image/gif;base64,",
    ]
    .iter()
    .any(|prefix| {
      self.color.strip_prefix(prefix).is_some_and(|data| {
        let payload = data.trim_end_matches('=');
        !payload.is_empty()
          && data.len() - payload.len() <= 2
          && payload
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/')
      })
    });
    if !(hex && shape_valid || image) {
      return Err(Error("color"));
    }
    if let Some(model) = &mut self.model {
      identifier(&mut model.provider, 80, "model.provider")?;
      identifier(&mut model.id, 200, "model.id")?;
    }
    for tool in &mut self.disabled_builtin_tools {
      identifier(tool, 64, "disabledBuiltinTools")?;
    }
    self.disabled_builtin_tools.sort_unstable();
    self.disabled_builtin_tools.dedup();
    Ok(self)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn validation_preserves_prompt_and_normalizes_identifiers() {
    let bot: BotDefinition = serde_json::from_value(serde_json::json!({"name":" Test ","color":"#abc","instructions":"  prompt\n", "model":{"provider":" p ","id":" m "},"disabledBuiltinTools":[" x ","x"]})).unwrap();
    let bot = bot.validate().unwrap();
    assert_eq!(bot.name, "Test");
    assert_eq!(bot.instructions, "  prompt\n");
    assert_eq!(bot.model.unwrap().provider, "p");
    assert_eq!(bot.disabled_builtin_tools, ["x"]);
    assert!(bot.notify_on_finish && bot.daily_check_ins && !bot.auto_speak);
  }
  #[test]
  fn validation_rejects_invalid_inputs() {
    for value in [
      serde_json::json!({"name":" ","color":"#abc"}),
      serde_json::json!({"name":"ok","color":"red"}),
      serde_json::json!({"name":"😀".repeat(41),"color":"#abc"}),
      serde_json::json!({"name":"ok","color":"data:image/png;base64,?"}),
    ] {
      assert!(serde_json::from_value::<BotDefinition>(value).unwrap().validate().is_err());
    }
    assert!(serde_json::from_value::<BotDefinition>(serde_json::json!({"name":"ok","color":"#abc","extra":true})).is_err());
    assert!(
      serde_json::from_value::<BotDefinition>(
        serde_json::json!({"name":"ok","color":"#abc","model":{"provider":"p","id":"m","unknown":1}})
      )
      .is_err()
    );
    for color in ["#abc::shape_3", "#aabbcc", "data:image/png;base64,YWJj"] {
      let bot: BotDefinition = serde_json::from_value(serde_json::json!({"name":"ok", "color":color})).unwrap();
      assert_eq!(bot.validate().unwrap().color, color);
    }
  }
}
