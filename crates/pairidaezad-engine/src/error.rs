use bot_runtime::Error as RuntimeError;
use protocol::{Organization, Routine, Space, StoredBot};
use uuid::{Error as UuidError, Uuid};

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
    id: Uuid,
  },
  /// A different writer updated this bot.
  #[error("bot revision conflict")]
  Conflict(Box<StoredBot>),
  /// A different writer updated this routine; it carries the routine as it is now.
  #[error("routine revision conflict")]
  RoutineConflict(Box<Routine>),
  /// A routine's cron patterns or time zone cannot be read.
  #[error("invalid schedule")]
  Schedule(#[source] RuntimeError),
  /// The bot already has as many active routines as a bot may.
  #[error("a bot may have at most {max} active routines")]
  RoutineLimit {
    /// The most active routines a bot may have.
    max: usize,
  },
  /// The routine's creator is no longer a member of its space, so it cannot be turned on.
  #[error("the routine's creator is no longer a member of its space")]
  CreatorNotMember,
  /// A run identifier is not a UUID.
  #[error("run identifier {id:?} is not a UUID")]
  InvalidRunId {
    /// The rejected text.
    id: String,
    /// The parse failure.
    #[source]
    source: UuidError,
  },
  /// A run identifier is a UUID of another version than 7.
  #[error("run identifier {id:?} is not a UUIDv7")]
  RunIdVersion {
    /// The rejected text.
    id: String,
  },
  /// A stored membership role this version does not know.
  #[error(transparent)]
  UnknownRole(#[from] protocol::Error),
  /// A stored message role this version does not know.
  #[error("unknown stored message role {role:?}")]
  UnknownMessageRole {
    /// The stored text.
    role: String,
  },
  /// A message identifier or cursor is not a UUIDv7.
  #[error("message identifier is not a UUIDv7")]
  InvalidMessageId(#[source] RuntimeError),
  /// Text that is no UUID was given as a bot, thread, space or person identifier, so nothing has that identifier.
  #[error("no bot, thread, space or person has that identifier")]
  UnknownId(#[source] bot_runtime::Error),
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
  /// Another worker took over the run under a newer fence, so this worker's write was refused.
  #[error("the run's lease was lost")]
  LeaseLost,
  /// No model is set up for the sender: no bot the message reaches resolves a model on one of their connections.
  #[error("connect a model to chat")]
  ModelRequired,
  /// No model adapter serves the provider a connection names.
  #[error("no model adapter serves provider {provider:?}")]
  UnsupportedProvider {
    /// The provider named.
    provider: String,
  },
  /// A new connection was saved without its key.
  #[error("a new connection needs its key")]
  MissingKey,
  /// The question waits on another person's answer.
  #[error("the question waits on another person")]
  NotYours,
  /// The run cannot be run again: it did not fail, it is not a reply to people, it was already retried, or the chat moved on.
  #[error("the run cannot be retried")]
  NotRetryable,
  /// A stored run failure this version does not know.
  #[error("unknown stored run value")]
  UnknownRunValue(#[source] bot_runtime::Error),
  /// A stored run status this version does not know.
  #[error("unknown stored run status {status:?}")]
  UnknownRunStatus {
    /// The stored text.
    status: String,
  },
  /// A stored run trigger this version does not know.
  #[error("unknown stored run trigger {trigger:?}")]
  UnknownRunTrigger {
    /// The stored text.
    trigger: String,
  },
  /// A connection outside the pool could not be opened.
  #[error(transparent)]
  Storage(#[from] pairidaezad_storage::Error),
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
  /// The bot runtime failed in a way that is not the engine's own failure.
  #[error("the bot runtime failed")]
  Runtime(#[source] RuntimeError),
}

/// Application operation result.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<RuntimeError> for Error {
  /// The runtime's refusal as the engine's of the same name, and the engine's own failure back out of the runtime that carried it.
  fn from(error: RuntimeError) -> Self {
    match error {
      RuntimeError::NotFound => Self::NotFound,
      RuntimeError::Forbidden => Self::Forbidden,
      RuntimeError::ModelRequired => Self::ModelRequired,
      RuntimeError::NotRetryable => Self::NotRetryable,
      RuntimeError::NotYours => Self::NotYours,
      RuntimeError::NotAsked => Self::NotAsked,
      RuntimeError::AlreadyAnswered => Self::AlreadyAnswered,
      RuntimeError::MessageIdClock => Self::MessageIdClock,
      RuntimeError::MessageIdTaken => Self::MessageIdTaken,
      RuntimeError::InvalidRelationship => Self::InvalidRelationship,
      RuntimeError::BotThread => Self::BotThread,
      RuntimeError::LeaseLost => Self::LeaseLost,
      RuntimeError::RoutineLimit { max } => Self::RoutineLimit { max },
      RuntimeError::CreatorNotMember => Self::CreatorNotMember,
      RuntimeError::ScheduleEmpty
      | RuntimeError::ScheduleZone { .. }
      | RuntimeError::ScheduleSeconds { .. }
      | RuntimeError::ScheduleCron { .. }
      | RuntimeError::ScheduleNext { .. }
      | RuntimeError::ScheduleOnceMixed { .. }
      | RuntimeError::ScheduleLocal { .. }
      | RuntimeError::ScheduleOnce
      | RuntimeError::SchedulePassed => Self::Schedule(error),
      RuntimeError::IdSyntax { .. } => Self::UnknownId(error),
      RuntimeError::MessageIdSyntax { .. } | RuntimeError::MessageIdVersion { .. } => Self::InvalidMessageId(error),
      RuntimeError::Host(host) => match host.downcast::<Self>() {
        Ok(own) => *own,
        Err(other) => Self::Runtime(RuntimeError::Host(other)),
      },
      other => Self::Runtime(other),
    }
  }
}
