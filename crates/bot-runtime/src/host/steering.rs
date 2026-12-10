use super::HostTypes;
use crate::{BotId, MessageId, PersonId, Run, RunId, Running, ThreadId};

/// A person's message held for a bot's busy run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
  /// The message.
  pub message: MessageId,
  /// The person who sent it.
  pub person: PersonId,
}

/// The messages people send a bot of a thread while one of its runs is busy: the run takes them when it reads the thread, or the run
/// that follows it answers them.
pub trait SteeringStore: HostTypes {
  /// Holds `message` of `thread`, from `person`, for `bot`. A message is held once; holding it again changes nothing.
  fn hold(
    &self,
    message: MessageId,
    thread: &ThreadId,
    bot: &BotId,
    person: &PersonId,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Gives a running run the messages held for its bot in its thread, from its person, that no run took yet. Answers them; none when
  /// its lease is lost.
  fn take_held(&self, run: &Run<Running>) -> impl Future<Output = Result<Vec<MessageId>, Self::Error>> + Send;

  /// The oldest message held for `bot` in `thread` that no run took. `None` when there is none.
  fn oldest_held(&self, thread: &ThreadId, bot: &BotId) -> impl Future<Output = Result<Option<Held>, Self::Error>> + Send;

  /// Gives `run` every message held for `bot` in `thread`, from `person`, that no run took yet.
  fn assign_held(
    &self,
    run: RunId,
    thread: &ThreadId,
    bot: &BotId,
    person: &PersonId,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Gives back, for no run to hold, the messages `run` took whose identifiers are greater than `after`, or all of them when `after`
  /// is `None`.
  fn release_held(&self, run: RunId, after: Option<MessageId>) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Forgets the messages `run` took.
  fn forget_answered(&self, run: RunId) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Forgets every message held in `thread`, taken or not.
  fn forget_held(&self, thread: &ThreadId) -> impl Future<Output = Result<(), Self::Error>> + Send;
}
