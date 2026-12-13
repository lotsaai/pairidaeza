use std::{
  fmt::{self, Display, Formatter},
  str::FromStr,
};

use uuid::Uuid;

use crate::Error;

macro_rules! id {
  ($(#[$meta:meta])* $name:ident) => {
    $(#[$meta])*
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct $name(Uuid);

    impl From<Uuid> for $name {
      fn from(uuid: Uuid) -> Self {
        Self(uuid)
      }
    }

    impl AsRef<Uuid> for $name {
      fn as_ref(&self) -> &Uuid {
        &self.0
      }
    }

    impl FromStr for $name {
      type Err = Error;

      fn from_str(text: &str) -> Result<Self, Error> {
        Uuid::try_parse(text).map(Self).map_err(|source| Error::IdSyntax { id: text.to_owned(), source })
      }
    }

    impl Display for $name {
      fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, f)
      }
    }
  };
}

id!(
  /// A bot's identifier.
  BotId
);
id!(
  /// A conversation's identifier; a bot's own conversation has the bot's id.
  ThreadId
);
id!(
  /// A space's identifier: the part of an organization that holds conversations, their bots and their people.
  SpaceId
);
id!(
  /// A person's identifier as the host stores them, for work done on their behalf.
  PersonId
);

id!(
  /// A routine's identifier.
  RoutineId
);

id!(
  /// A model connection's identifier, scoped to the person whose connection it is.
  ConnectionId
);

impl From<BotId> for ThreadId {
  /// The bot's own conversation, which has the bot's identifier.
  fn from(bot: BotId) -> Self {
    Self(bot.0)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn an_identifier_reads_back_from_its_text() {
    let id = BotId::from(Uuid::now_v7());
    assert_eq!(id.to_string().parse::<BotId>().expect("parse"), id);
  }

  #[test]
  fn text_that_is_no_uuid_is_refused_with_the_text() {
    let refused = "chief".parse::<BotId>().expect_err("refused");
    assert!(matches!(refused, Error::IdSyntax { id, .. } if id == "chief"));
  }
}
