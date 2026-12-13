use std::{error::Error as StdError, result::Result as StdResult};

use croner::CronError;
use jiff::Error as JiffError;
use protocol::SignInProvider;
use thiserror::Error;
use uuid::Error as UuidError;

/// A bot runtime failure: a malformed value, an operation the runtime refused, or the host's failure.
#[derive(Debug, Error)]
pub enum Error {
  /// A bot, thread, space or person identifier is not a UUID.
  #[error("{id:?} is not a UUID")]
  IdSyntax {
    /// The rejected text.
    id: String,
    /// The parse failure.
    #[source]
    source: UuidError,
  },
  /// A message identifier is not a UUID.
  #[error("{id:?} is not a UUID")]
  MessageIdSyntax {
    /// The rejected text.
    id: String,
    /// The parse failure.
    #[source]
    source: UuidError,
  },
  /// A message identifier is a UUID of another version than 7, so it does not sort by time.
  #[error("{id:?} is not a UUIDv7")]
  MessageIdVersion {
    /// The rejected text.
    id: String,
  },
  /// Text that names no run failure.
  #[error("{failure:?} is not a run failure")]
  RunFailure {
    /// The rejected text.
    failure: String,
  },
  /// The thread, message, run, space or bot does not exist, or the caller does not reach it.
  #[error("not found")]
  NotFound,
  /// The caller reaches the thread, but the message is another person's.
  #[error("not allowed for this role")]
  Forbidden,
  /// No model is set up for the sender: no bot the message reaches resolves a model on one of their connections.
  #[error("connect a model to chat")]
  ModelRequired,
  /// The run cannot be run again: it did not fail, it is not a reply to people, it is another person's, it was already retried, or
  /// the chat moved on.
  #[error("the run cannot be retried")]
  NotRetryable,
  /// The question waits on another person's answer.
  #[error("the question waits on another person")]
  NotYours,
  /// The message holds no question, or the question does not offer the action.
  #[error("no question offers that answer")]
  NotAsked,
  /// The question was already answered otherwise.
  #[error("the question is already answered")]
  AlreadyAnswered,
  /// A new message's identifier is more than five minutes from the clock.
  #[error("message identifier is too far from the clock")]
  MessageIdClock,
  /// The identifier belongs to another message: another person's, or one of another thread.
  #[error("message identifier is taken")]
  MessageIdTaken,
  /// A reply names a message of another thread, a group names a bot of another space, or a group is full.
  #[error("invalid space or parent")]
  InvalidRelationship,
  /// A bot's own thread goes with the bot; only groups are deleted on their own.
  #[error("a bot's own chat cannot be deleted")]
  BotThread,
  /// Another worker took the run over under a newer fence, or a person stopped it, so the write was refused.
  #[error("the run's lease was lost")]
  LeaseLost,
  /// A schedule holds no cron pattern.
  #[error("a schedule needs at least one cron pattern")]
  ScheduleEmpty,
  /// The time zone database does not know a schedule's time zone.
  #[error("{zone:?} is not a known time zone")]
  ScheduleZone {
    /// The rejected zone.
    zone: String,
    /// The lookup failure.
    #[source]
    source: JiffError,
  },
  /// A schedule's cron pattern has a seconds field; schedules have minute granularity.
  #[error("{cron:?} has a seconds field")]
  ScheduleSeconds {
    /// The rejected pattern.
    cron: String,
  },
  /// The cron parser refused a schedule's pattern.
  #[error("{cron:?} is not a cron pattern")]
  ScheduleCron {
    /// The rejected pattern.
    cron: String,
    /// The parse failure.
    #[source]
    source: CronError,
  },
  /// A schedule's cron pattern names no instant the search reaches.
  #[error("{cron:?} has no next slot")]
  ScheduleNext {
    /// The pattern.
    cron: String,
    /// The search failure.
    #[source]
    source: CronError,
  },
  /// A one-shot pattern comes with other patterns; a one-shot schedule holds only its date.
  #[error("{cron:?} names a single date and cannot be combined with other patterns")]
  ScheduleOnceMixed {
    /// The one-shot pattern.
    cron: String,
  },
  /// A one-shot schedule's date is not a time in its zone.
  #[error("{cron:?} is not a time in its zone")]
  ScheduleLocal {
    /// The one-shot pattern.
    cron: String,
    /// The conversion failure.
    #[source]
    source: JiffError,
  },
  /// A one-shot schedule is set from chat, by a bot; a person's routines repeat.
  #[error("a single date is set from chat")]
  ScheduleOnce,
  /// A one-shot schedule's date has already passed.
  #[error("that time has already passed")]
  SchedulePassed,
  /// The routine changed since the caller read it.
  #[error("the routine changed since it was read")]
  StaleRevision,
  /// The runtime calls no model of the provider.
  #[error("no model adapter serves provider {provider:?}")]
  UnsupportedProvider {
    /// The provider named.
    provider: String,
  },
  /// The provider did not list its models.
  #[error("provider {provider:?} did not list its models")]
  ModelListing {
    /// The provider asked.
    provider: String,
    /// The runtime's failure.
    #[source]
    source: Box<dyn StdError + Send + Sync + 'static>,
  },
  /// Signing in to a provider failed: it gave no device code, the person refused or let the code expire, the provider refused the
  /// sign-in or the code exchange, or it gave no credential.
  #[error("signing in to {provider:?} failed")]
  SignIn {
    /// The provider signed in to.
    provider: SignInProvider,
    /// The runtime's failure.
    #[source]
    source: Box<dyn StdError + Send + Sync + 'static>,
  },
  /// The value pasted back from a sign-in page holds no code.
  #[error("the pasted value holds no sign-in code")]
  NoSignInCode,
  /// The value pasted back from a sign-in page names another sign-in's state.
  #[error("the pasted value belongs to another sign-in")]
  SignInState,
  /// The bot already has as many active routines as a bot may.
  #[error("a bot may have at most {max} active routines")]
  RoutineLimit {
    /// The most active routines a bot may have.
    max: usize,
  },
  /// The routine's creator, whose models its runs use, is no longer a member of its space, so it cannot be turned on.
  #[error("the routine's creator is no longer a member of its space")]
  CreatorNotMember,
  /// The host failed.
  #[error("the host failed")]
  Host(#[source] Box<dyn StdError + Send + Sync + 'static>),
}

/// Bot runtime result.
pub type Result<T, E = Error> = StdResult<T, E>;
