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

/// What a bot run reads of conversations, implemented by the host; the implementation decides which threads are visible.
pub trait ConversationState {
  /// The host's failure type.
  type Error;

  /// The thread with its participants, or `None` when it does not exist or is not visible.
  fn thread(&self, id: &ThreadId) -> impl Future<Output = Result<Option<Thread>, Self::Error>> + Send;
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn participants_are_the_direct_bot_or_the_groups_bots_in_order() {
    let bot = |id: &str| BotId::from(id.to_owned());
    let direct = Thread {
      id: ThreadId::from("a".to_owned()),
      kind: ThreadKind::Direct(bot("a")),
    };
    assert_eq!(direct.participants(), [bot("a")]);
    let group = Thread {
      id: ThreadId::from("g".to_owned()),
      kind: ThreadKind::Group {
        name: "Launch".into(),
        bots: vec![bot("b"), bot("a")],
      },
    };
    assert_eq!(group.participants(), [bot("b"), bot("a")]);
  }
}
