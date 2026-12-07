use protocol::{BotDefinition, ComputerMode, ReplyMode};

use crate::BotId;

/// The bot every space starts with; the same values a new bot gets in the UI.
#[must_use]
pub fn default_bot() -> BotDefinition {
  BotDefinition {
    name: "Assistant".into(),
    description: String::new(),
    instructions: String::new(),
    color: "#F5A03C".into(),
    avatar_set: None,
    notify_on_finish: true,
    computer_mode: ComputerMode::Team,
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
    reply_mode: ReplyMode::Chat,
    disabled_builtin_tools: Vec::new(),
  }
}

/// A bot: its identity, its optional parent, and its configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bot {
  /// The bot's identifier.
  pub id: BotId,
  /// The bot that created this one, when it still exists.
  pub parent_bot_id: Option<BotId>,
  /// The bot's configuration.
  pub definition: BotDefinition,
}

/// What a bot run reads of bots, implemented by the host; the implementation decides which bots are visible.
pub trait BotState {
  /// The host's failure type.
  type Error;

  /// The bot, or `None` when it does not exist or is not visible.
  fn bot(&self, id: &BotId) -> impl Future<Output = Result<Option<Bot>, Self::Error>> + Send;
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn stored_minimal_definitions_take_the_documented_defaults() {
    let stored: BotDefinition = serde_json::from_value(serde_json::json!({"name": "Bot", "color": "#123456"})).expect("definition");
    assert_eq!(
      stored,
      BotDefinition {
        name: "Bot".into(),
        color: "#123456".into(),
        ..default_bot()
      }
    );
    let value = serde_json::to_value(default_bot()).expect("serialize");
    assert_eq!(serde_json::from_value::<BotDefinition>(value).expect("round trip"), default_bot());
  }
}
