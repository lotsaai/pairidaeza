use protocol::BotDefinition;

use crate::BotId;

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
