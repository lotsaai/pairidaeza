use std::{
  fmt::{self, Display, Formatter},
  str::FromStr,
  time::SystemTime,
};

use futures_core::Stream;
use protocol::{MessageBlock, MessageRole};
use uuid::{Uuid, Version};

use crate::{BotId, Error, Result, ThreadId};

/// A message's identifier: a UUIDv7, so identifiers sort in the order the messages were written and carry the time they were made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MessageId(Uuid);

impl MessageId {
  /// Parse a UUIDv7.
  ///
  /// # Errors
  /// Returns an error for text that is not a UUID, or is a UUID of another version.
  pub fn parse(text: &str) -> Result<Self> {
    let uuid = Uuid::try_parse(text).map_err(|source| Error::MessageIdSyntax {
      id: text.to_owned(),
      source,
    })?;
    if uuid.get_version() == Some(Version::SortRand) {
      Ok(Self(uuid))
    } else {
      Err(Error::MessageIdVersion { id: text.to_owned() })
    }
  }

  /// The identifier as a UUID.
  #[must_use]
  pub fn as_uuid(&self) -> &Uuid {
    &self.0
  }

  /// The time the identifier was made, in milliseconds since the Unix epoch.
  #[must_use]
  pub fn unix_millis(&self) -> u64 {
    let (seconds, nanoseconds) = self.0.get_timestamp().map_or((0, 0), |timestamp| timestamp.to_unix());
    seconds.saturating_mul(1000).saturating_add(u64::from(nanoseconds / 1_000_000))
  }
}

impl From<Uuid> for MessageId {
  /// Wraps a UUID the storage layer holds as a UUIDv7.
  fn from(uuid: Uuid) -> Self {
    Self(uuid)
  }
}

impl Display for MessageId {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Display::fmt(&self.0, f)
  }
}

/// Who wrote a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
  /// A person.
  User,
  /// A bot.
  Bot,
  /// The application.
  System,
}

impl Role {
  /// The role as stored.
  #[must_use]
  pub fn as_str(self) -> &'static str {
    match self {
      Self::User => "user",
      Self::Bot => "bot",
      Self::System => "system",
    }
  }
}

impl FromStr for Role {
  type Err = Error;

  fn from_str(role: &str) -> Result<Self> {
    match role {
      "user" => Ok(Self::User),
      "bot" => Ok(Self::Bot),
      "system" => Ok(Self::System),
      _ => Err(Error::Role { role: role.to_owned() }),
    }
  }
}

impl From<Role> for MessageRole {
  fn from(role: Role) -> Self {
    match role {
      Role::User => Self::User,
      Role::Bot => Self::Bot,
      Role::System => Self::System,
    }
  }
}

impl From<MessageRole> for Role {
  fn from(role: MessageRole) -> Self {
    match role {
      MessageRole::User => Self::User,
      MessageRole::Bot => Self::Bot,
      MessageRole::System => Self::System,
    }
  }
}

/// One message of a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
  /// The message's identifier.
  pub id: MessageId,
  /// The conversation it belongs to.
  pub thread_id: ThreadId,
  /// Who wrote it.
  pub role: Role,
  /// What it says.
  pub blocks: Vec<MessageBlock>,
  /// The bot that wrote it, while the bot exists.
  pub bot_id: Option<BotId>,
  /// The person that wrote it; they may since have left, so this names no row.
  pub author_user_id: Option<String>,
  /// The message of the same conversation that it answers, while that message exists.
  pub reply_to: Option<MessageId>,
  /// When it was written.
  pub created_at: SystemTime,
}

/// Which messages of a conversation to read: those older than `before`, or the newest when absent, at most `limit` of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
  /// Read messages older than this one.
  pub before: Option<MessageId>,
  /// Read at most this many.
  pub limit: u32,
}

/// What a bot run reads of messages, implemented by the host; the implementation decides which conversations are visible.
pub trait MessageState {
  /// The host's failure type.
  type Error;

  /// The messages of a conversation, newest first, from `page`. The stream ends early when the reader stops polling it.
  ///
  /// It yields the host's not-found failure when the conversation does not exist or is not visible.
  fn history(&self, thread: &ThreadId, page: Page) -> impl Stream<Item = Result<Message, Self::Error>> + Send;
}

#[cfg(test)]
mod tests {
  use super::*;
  use uuid::{NoContext, Timestamp};

  #[test]
  fn an_identifier_is_a_uuid_v7_that_remembers_when_it_was_made() {
    let made = Uuid::new_v7(Timestamp::from_unix(NoContext, 1_700_000_000, 123_000_000));
    let id = MessageId::parse(&made.to_string()).expect("a UUIDv7");
    assert_eq!(id.unix_millis(), 1_700_000_000_123);
    assert_eq!(id.to_string(), made.to_string());
    assert!(MessageId::parse("67e55044-10b1-426f-9247-bb680e5fe0c8").is_err_and(|error| matches!(error, Error::MessageIdVersion { .. })));
    assert!(MessageId::parse("message-1").is_err_and(|error| matches!(error, Error::MessageIdSyntax { .. })));
  }

  #[test]
  fn identifiers_sort_in_the_order_they_were_made() {
    let at = |seconds| MessageId::from(Uuid::new_v7(Timestamp::from_unix(NoContext, seconds, 0)));
    assert!(at(1_700_000_000) < at(1_700_000_001));
  }

  #[test]
  fn roles_round_trip_through_their_stored_text() {
    for role in [Role::User, Role::Bot, Role::System] {
      assert_eq!(role.as_str().parse::<Role>().expect("a stored role"), role);
      assert_eq!(Role::from(MessageRole::from(role)), role);
    }
    assert!(matches!("admin".parse::<Role>(), Err(Error::Role { role }) if role == "admin"));
  }
}
