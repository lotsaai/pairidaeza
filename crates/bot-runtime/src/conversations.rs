use std::slice;

use crate::{BotId, ThreadId};

/// Who a conversation is with, mirroring the stored rule that a thread belongs to one bot or has one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadKind {
  /// A bot's own one-to-one conversation.
  Direct(BotId),
  /// A named group of bots, in order.
  Group {
    /// The group's name.
    name: String,
    /// The group's bots, in order.
    bots: Vec<BotId>,
  },
}

/// A conversation and its participants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
  /// The conversation's identifier.
  pub id: ThreadId,
  /// One bot, or a group of them.
  pub kind: ThreadKind,
}

impl Thread {
  /// The bots taking part, in order.
  #[must_use]
  pub fn participants(&self) -> &[BotId] {
    match &self.kind {
      ThreadKind::Direct(bot) => slice::from_ref(bot),
      ThreadKind::Group { bots, .. } => bots,
    }
  }
}

#[cfg(test)]
mod tests {
  use uuid::Uuid;

  use super::*;

  #[test]
  fn participants_are_the_direct_bot_or_the_groups_bots_in_order() {
    let (a, b) = (BotId::from(Uuid::now_v7()), BotId::from(Uuid::now_v7()));
    let direct = Thread {
      id: ThreadId::from(a),
      kind: ThreadKind::Direct(a),
    };
    assert_eq!(direct.participants(), [a]);
    let group = Thread {
      id: ThreadId::from(Uuid::now_v7()),
      kind: ThreadKind::Group {
        name: "Launch".into(),
        bots: vec![b, a],
      },
    };
    assert_eq!(group.participants(), [b, a]);
  }
}
