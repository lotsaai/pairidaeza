use protocol::{Organization, Space, StoredBot};

/// Application operation failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// Invalid space or parent relationship.
  #[error("invalid space or parent")]
  InvalidRelationship,
  /// The resource does not exist, or the caller cannot see it.
  #[error("not found")]
  NotFound,
  /// The caller can see the resource but their role does not allow the change.
  #[error("not allowed for this role")]
  Forbidden,
  /// An organization's default space cannot be deleted.
  #[error("default space cannot be deleted")]
  DefaultSpace,
  /// A personal organization cannot be deleted.
  #[error("personal organization cannot be deleted")]
  PersonalOrganization,
  /// A different writer renamed this organization.
  #[error("organization revision conflict")]
  OrganizationConflict(Box<Organization>),
  /// A different writer renamed this space.
  #[error("space revision conflict")]
  SpaceConflict(Box<Space>),
  /// The owner's default bot cannot be deleted.
  #[error("default bot cannot be deleted")]
  DefaultBot,
  /// A bot's own chat goes with the bot; only group chats are deleted on their own.
  #[error("a bot's own chat cannot be deleted")]
  BotThread,
  /// A stored thread has no title: its bot is missing or its definition has no name.
  #[error("thread {id} has no title")]
  UntitledThread {
    /// The thread's identifier.
    id: String,
  },
  /// A different writer updated this bot.
  #[error("bot revision conflict")]
  Conflict(Box<StoredBot>),
  /// A stored membership role this version does not know.
  #[error(transparent)]
  UnknownRole(#[from] protocol::Error),
  /// A stored message role this version does not know.
  #[error("unknown stored message role")]
  UnknownMessageRole(#[source] bot_runtime::Error),
  /// A message identifier or cursor is not a UUIDv7.
  #[error(transparent)]
  InvalidMessageId(#[from] bot_runtime::Error),
  /// A new message's identifier is more than five minutes from the server's clock.
  #[error("message identifier is too far from the server clock")]
  MessageIdClock,
  /// The identifier belongs to another message: another person's, or one of another thread.
  #[error("message identifier is taken")]
  MessageIdTaken,
  /// The message holds no question, or the question does not offer the action.
  #[error("no question offers that answer")]
  NotAsked,
  /// The question was already answered with another action.
  #[error("the question is already answered")]
  AlreadyAnswered,
  /// An imported message's age reaches before the clock's earliest time.
  #[error("an imported message is older than the clock can represent")]
  ImportedTime,
  /// A sealed value could not be sealed or opened.
  #[error(transparent)]
  Cipher(#[from] pairidaeza_cipher::Error),
  /// Text could not be analyzed, or a search beacon could not be computed.
  #[error(transparent)]
  Search(#[from] pairidaeza_search::Error),
  /// No PostgreSQL connection could be checked out of the pool.
  #[error(transparent)]
  Pool(#[from] deadpool_postgres::PoolError),
  /// PostgreSQL operation or configuration failure.
  #[error(transparent)]
  Postgres(#[from] tokio_postgres::Error),
  /// Stored JSON is invalid.
  #[error(transparent)]
  Json(#[from] serde_json::Error),
  /// Revision is not representable.
  #[error(transparent)]
  Revision(#[from] std::num::TryFromIntError),
  /// Stored timestamp is outside the supported range.
  #[error(transparent)]
  Timestamp(#[from] jiff::Error),
}

/// Application operation result.
pub type Result<T, E = Error> = std::result::Result<T, E>;
