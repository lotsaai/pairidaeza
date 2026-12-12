//! A bot's run of one turn, as a state machine the compiler checks: each state is its own type, and a transition consumes the run in
//! one state and returns it in the next, so a run that is not running cannot complete and a settled run cannot move at all.
//!
//! The host persists each transition under the run's fence: a write names the fence it holds, and a worker whose lease another
//! worker took over holds an older fence and writes nothing.

use std::{
  fmt::{self, Display, Formatter},
  str::FromStr,
};

use protocol::{RunError, RunErrorKind, RunErrorRecovery, RunState};
use uuid::Uuid;

use crate::{BotId, Error, Result, ThreadId};

/// A run's identifier: a UUIDv7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunId(Uuid);

impl From<Uuid> for RunId {
  fn from(uuid: Uuid) -> Self {
    Self(uuid)
  }
}

impl AsRef<Uuid> for RunId {
  fn as_ref(&self) -> &Uuid {
    &self.0
  }
}

impl Display for RunId {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Display::fmt(&self.0, f)
  }
}

/// A worker process that claims runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorkerId(Uuid);

impl From<Uuid> for WorkerId {
  fn from(uuid: Uuid) -> Self {
    Self(uuid)
  }
}

impl AsRef<Uuid> for WorkerId {
  fn as_ref(&self) -> &Uuid {
    &self.0
  }
}

/// How many times a run has been claimed: each claim takes the next fence, so a write under an older one is stale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fence(i64);

impl Fence {
  /// The fence the next claim takes.
  #[must_use]
  pub fn next(self) -> Self {
    Self(self.0.saturating_add(1))
  }
}

impl From<i64> for Fence {
  fn from(fence: i64) -> Self {
    Self(fence)
  }
}

impl From<Fence> for i64 {
  fn from(fence: Fence) -> Self {
    fence.0
  }
}

/// A worker's hold on a running run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
  /// The worker holding the run.
  pub owner: WorkerId,
  /// The fence of the claim.
  pub fence: Fence,
}

/// A run that waits for a worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Queued;

/// A run a worker holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
  lease: Lease,
}

/// A run that asked the person a question and waits for the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitingInput;

/// A run that finished its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completed;

/// A run that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
  failure: RunFailure,
}

/// A run someone stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// A state a run can be in, and the status the host stores a run in that state with.
pub trait State {
  /// The stored status of a run in this state.
  const STATUS: RunStatus;
}

impl State for Queued {
  const STATUS: RunStatus = RunStatus::Queued;
}

impl State for Running {
  const STATUS: RunStatus = RunStatus::Running;
}

impl State for WaitingInput {
  const STATUS: RunStatus = RunStatus::WaitingInput;
}

impl State for Completed {
  const STATUS: RunStatus = RunStatus::Completed;
}

impl State for Failed {
  const STATUS: RunStatus = RunStatus::Failed;
}

impl State for Cancelled {
  const STATUS: RunStatus = RunStatus::Cancelled;
}

/// A state a person may stop a run in.
pub trait Cancellable: State {}

/// Declares the states a person may stop a run in, and lists their statuses for the write that stops every such run of a thread.
macro_rules! cancellable {
  ($($state:ty),+) => {
    $(impl Cancellable for $state {})+

    impl RunStatus {
      /// The statuses a person may stop a run in, as stored.
      pub const CANCELLABLE: &'static [Self] = &[$(<$state as State>::STATUS),+];
    }
  };
}

cancellable!(Queued, Running, WaitingInput);

impl<S: State> Run<S> {
  /// The status the host stores the run with.
  #[must_use]
  pub fn status(&self) -> RunStatus {
    S::STATUS
  }
}

/// One bot's run of one turn in a thread, in state `S`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run<S> {
  id: RunId,
  thread: ThreadId,
  bot: BotId,
  fence: Fence,
  state: S,
}

impl<S> Run<S> {
  /// The run's identifier.
  #[must_use]
  pub fn id(&self) -> RunId {
    self.id
  }

  /// The thread the run answers in.
  #[must_use]
  pub fn thread(&self) -> &ThreadId {
    &self.thread
  }

  /// The bot whose turn it is.
  #[must_use]
  pub fn bot(&self) -> &BotId {
    &self.bot
  }

  /// The fence of the run's latest claim.
  #[must_use]
  pub fn fence(&self) -> Fence {
    self.fence
  }

  fn into_state<T>(self, state: T) -> Run<T> {
    Run {
      id: self.id,
      thread: self.thread,
      bot: self.bot,
      fence: self.fence,
      state,
    }
  }
}

impl<S: Cancellable> Run<S> {
  /// Someone stopped the run.
  #[must_use]
  pub fn cancel(self) -> Run<Cancelled> {
    self.into_state(Cancelled)
  }
}

impl Run<Queued> {
  /// A new run, never claimed.
  #[must_use]
  pub fn new(id: RunId, thread: ThreadId, bot: BotId) -> Self {
    Self {
      id,
      thread,
      bot,
      fence: Fence::default(),
      state: Queued,
    }
  }
}

impl Run<Running> {
  /// A running run as stored, under `lease`.
  #[must_use]
  pub fn restore(id: RunId, thread: ThreadId, bot: BotId, lease: Lease) -> Self {
    Self {
      id,
      thread,
      bot,
      fence: lease.fence,
      state: Running { lease },
    }
  }

  /// The worker's hold on the run.
  #[must_use]
  pub fn lease(&self) -> &Lease {
    &self.state.lease
  }

  /// The bot asked the person a question and waits for the answer.
  #[must_use]
  pub fn ask(self) -> Run<WaitingInput> {
    self.into_state(WaitingInput)
  }

  /// The bot finished its turn.
  #[must_use]
  pub fn complete(self) -> Run<Completed> {
    self.into_state(Completed)
  }

  /// The turn failed for good.
  #[must_use]
  pub fn fail(self, failure: RunFailure) -> Run<Failed> {
    self.into_state(Failed { failure })
  }

  /// The turn failed in a way worth trying again: the run waits for a worker again, and the next claim takes a newer fence.
  #[must_use]
  pub fn retry(self) -> Run<Queued> {
    self.into_state(Queued)
  }
}

impl Run<Failed> {
  /// Why the run failed.
  #[must_use]
  pub fn failure(&self) -> RunFailure {
    self.state.failure
  }
}

/// Where a run is in its life. A worker claims a queued run as `Leased`, starts it `Running`, and settles it; a run waiting on a person
/// is queued again by their answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunStatus {
  /// Waiting for a worker.
  Queued,
  /// Claimed by a worker that has not started it.
  Leased,
  /// A worker is running its turn.
  Running,
  /// Waiting for the person to answer a question.
  WaitingInput,
  /// Waiting for the person to hand back a computer they took over.
  WaitingTakeover,
  /// Finished its turn.
  Completed,
  /// Stopped by an error.
  Failed,
  /// Stopped by a person.
  Cancelled,
}

impl RunStatus {
  /// Every status.
  pub const ALL: [Self; 8] = [
    Self::Queued,
    Self::Leased,
    Self::Running,
    Self::WaitingInput,
    Self::WaitingTakeover,
    Self::Completed,
    Self::Failed,
    Self::Cancelled,
  ];
}

impl AsRef<str> for RunStatus {
  /// The status as stored.
  fn as_ref(&self) -> &str {
    match self {
      Self::Queued => "queued",
      Self::Leased => "leased",
      Self::Running => "running",
      Self::WaitingInput => "waiting_input",
      Self::WaitingTakeover => "waiting_takeover",
      Self::Completed => "completed",
      Self::Failed => "failed",
      Self::Cancelled => "cancelled",
    }
  }
}

impl RunStatus {
  /// Whether the bot is working on the run, which the chat shows as working.
  #[must_use]
  pub fn is_working(self) -> bool {
    matches!(self, Self::Queued | Self::Leased | Self::Running)
  }

  /// Whether the run waits on its person: an answer or a computer handed back.
  #[must_use]
  pub fn is_waiting_on_user(self) -> bool {
    matches!(self, Self::WaitingInput | Self::WaitingTakeover)
  }

  /// Whether a run in this status holds its thread's queue for its bot: a message then steers it or waits for it.
  #[must_use]
  pub fn holds_queue(self) -> bool {
    matches!(self, Self::Queued | Self::Leased | Self::Running | Self::WaitingTakeover)
  }

  /// Whether the chat shows the run, working or waiting on its person.
  #[must_use]
  pub fn is_active(self) -> bool {
    self.is_working() || self.is_waiting_on_user()
  }
}

impl FromStr for RunStatus {
  type Err = Error;

  fn from_str(status: &str) -> Result<Self> {
    Self::ALL
      .into_iter()
      .find(|known| known.as_ref() == status)
      .ok_or_else(|| Error::RunStatus { status: status.to_owned() })
  }
}

impl From<RunStatus> for RunState {
  fn from(status: RunStatus) -> Self {
    match status {
      RunStatus::Queued => Self::Queued,
      RunStatus::Leased => Self::Leased,
      RunStatus::Running => Self::Running,
      RunStatus::WaitingInput => Self::WaitingInput,
      RunStatus::WaitingTakeover => Self::WaitingTakeover,
      RunStatus::Completed => Self::Completed,
      RunStatus::Failed => Self::Failed,
      RunStatus::Cancelled => Self::Cancelled,
    }
  }
}

/// What started a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunTrigger {
  /// A person's message.
  User,
  /// A routine's schedule.
  Routine,
  /// Steering that waited for the run before it to end.
  Resume,
  /// A person's reaction to a message.
  Reaction,
  /// The bot's creation, which introduces it.
  Created,
}

impl RunTrigger {
  /// Every trigger.
  pub const ALL: [Self; 5] = [Self::User, Self::Routine, Self::Resume, Self::Reaction, Self::Created];
}

impl AsRef<str> for RunTrigger {
  /// The trigger as stored.
  fn as_ref(&self) -> &str {
    match self {
      Self::User => "user",
      Self::Routine => "routine",
      Self::Resume => "resume",
      Self::Reaction => "reaction",
      Self::Created => "created",
    }
  }
}

impl RunTrigger {
  /// Whether the run's turn is part of its thread's conversation, so a person's message sent while it works steers it. A routine's
  /// or a creation's turn carries its own prompt; a message sent meanwhile waits for a run of its own.
  #[must_use]
  pub fn is_conversational(self) -> bool {
    !matches!(self, Self::Routine | Self::Created)
  }

  /// Whether a failed run of this trigger may be run again from the chat: a reply to people, not a routine or an introduction.
  #[must_use]
  pub fn is_retryable(self) -> bool {
    self.is_conversational()
  }
}

impl FromStr for RunTrigger {
  type Err = Error;

  fn from_str(trigger: &str) -> Result<Self> {
    Self::ALL
      .into_iter()
      .find(|known| known.as_ref() == trigger)
      .ok_or_else(|| Error::RunTrigger {
        trigger: trigger.to_owned(),
      })
  }
}

/// Why a run failed, as the run stores it: the kind of problem, what the person reads about it, the action that fixes it, and whether
/// trying again later may work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunFailure {
  /// The provider account is out of credit.
  Credit,
  /// The provider is rate limiting requests.
  Rate,
  /// The provider rejected the key.
  Auth,
  /// The provider cannot run this model.
  Model,
  /// The conversation is too long for the model.
  Context,
  /// The model returned nothing usable.
  Output,
  /// The provider is overloaded.
  Overloaded,
  /// The provider could not be reached.
  Unreachable,
  /// The provider took too long.
  Timeout,
  /// The provider returned an error with no better reading.
  Provider,
  /// No model is set up for the person, or the one chosen has no connection.
  ModelRequired,
  /// Something failed in the server.
  Internal,
}

impl RunFailure {
  /// Every failure.
  pub const ALL: [Self; 12] = [
    Self::Credit,
    Self::Rate,
    Self::Auth,
    Self::Model,
    Self::Context,
    Self::Output,
    Self::Overloaded,
    Self::Unreachable,
    Self::Timeout,
    Self::Provider,
    Self::ModelRequired,
    Self::Internal,
  ];
}

impl AsRef<str> for RunFailure {
  /// The failure as stored.
  fn as_ref(&self) -> &str {
    match self {
      Self::Credit => "credit",
      Self::Rate => "rate",
      Self::Auth => "auth",
      Self::Model => "model",
      Self::Context => "context",
      Self::Output => "output",
      Self::Overloaded => "overloaded",
      Self::Unreachable => "unreachable",
      Self::Timeout => "timeout",
      Self::Provider => "provider",
      Self::ModelRequired => "model_required",
      Self::Internal => "internal",
    }
  }
}

impl RunFailure {
  /// Whose problem it is, when it is the person's provider account, key, plan or model choice, or a model's unusable answer.
  #[must_use]
  pub fn kind(self) -> Option<RunErrorKind> {
    match self {
      Self::Credit => Some(RunErrorKind::Credit),
      Self::Rate => Some(RunErrorKind::Rate),
      Self::Auth => Some(RunErrorKind::Auth),
      Self::Model => Some(RunErrorKind::Model),
      Self::Context => Some(RunErrorKind::Context),
      Self::Output => Some(RunErrorKind::Output),
      Self::Overloaded | Self::Unreachable | Self::Timeout | Self::Provider | Self::ModelRequired | Self::Internal => None,
    }
  }

  /// What the person reads about it; never a provider's or the server's own diagnostics.
  #[must_use]
  pub fn summary(self) -> &'static str {
    match self {
      Self::Credit => "Your model provider account is out of credits. Add credits or choose another model.",
      Self::Rate => "Your model provider is rate limiting requests. Try again shortly.",
      Self::Auth => "Your model provider rejected the API key. Check your connection settings.",
      Self::Model => "Your model provider can't run this model.",
      Self::Context => "This conversation is too long for the model. Retrying won't help. Start a new chat or shorten your message.",
      Self::Output => "The model returned an unusable response. Try again.",
      Self::Overloaded => "Your model provider is overloaded right now. Try again in a moment.",
      Self::Unreachable => "Your model provider couldn't be reached. Check that it's running.",
      Self::Timeout => "Your model provider took too long to respond. Try again.",
      Self::Provider => "The model provider returned an error.",
      Self::ModelRequired => "Connect a model in Settings to chat.",
      Self::Internal => "Something went wrong. Try again.",
    }
  }

  /// The one action that fixes it: the model connections for a key or a missing model, another model for an account or model the
  /// provider will not serve. Transient failures carry none; their summary says to try again.
  #[must_use]
  pub fn recovery(self) -> Option<RunErrorRecovery> {
    match self {
      Self::Auth | Self::ModelRequired => Some(RunErrorRecovery::Connection),
      Self::Credit | Self::Model | Self::Context | Self::Output => Some(RunErrorRecovery::Model),
      Self::Rate | Self::Overloaded | Self::Unreachable | Self::Timeout | Self::Provider | Self::Internal => None,
    }
  }

  /// Whether the chat offers to run the reply again: a failure with a fix offers only the fix, except an unusable answer, which the
  /// same model often gets right the second time.
  #[must_use]
  pub fn offers_retry(self) -> bool {
    self.recovery().is_none() || self == Self::Output
  }

  /// The failure as a chat or a routine's history shows it, for a run started by `trigger`, which decides whether it may be retried.
  #[must_use]
  pub fn error(self, trigger: RunTrigger) -> RunError {
    RunError {
      summary: self.summary().to_owned(),
      kind: self.kind(),
      recovery: self.recovery(),
      retryable: trigger.is_retryable() && self.offers_retry(),
    }
  }

  /// Whether the worker tries again by itself after a pause: the provider was busy, slow or out of reach, or the server failed.
  #[must_use]
  pub fn is_transient(self) -> bool {
    matches!(
      self,
      Self::Rate | Self::Overloaded | Self::Unreachable | Self::Timeout | Self::Internal
    )
  }

  /// Whether a backup model may succeed where this one failed: anything but a problem every model of the conversation shares.
  #[must_use]
  pub fn falls_back(self) -> bool {
    !matches!(self, Self::Context | Self::ModelRequired | Self::Internal)
  }
}

impl FromStr for RunFailure {
  type Err = Error;

  fn from_str(failure: &str) -> Result<Self> {
    Self::ALL
      .into_iter()
      .find(|known| known.as_ref() == failure)
      .ok_or_else(|| Error::RunFailure {
        failure: failure.to_owned(),
      })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn statuses_and_triggers_round_trip_through_their_stored_text() {
    for status in RunStatus::ALL {
      assert_eq!(status.as_ref().parse::<RunStatus>().expect("a stored status"), status);
    }
    for trigger in RunTrigger::ALL {
      assert_eq!(trigger.as_ref().parse::<RunTrigger>().expect("a stored trigger"), trigger);
    }
  }

  #[test]
  fn only_conversational_runs_take_steering() {
    assert!(RunTrigger::User.is_conversational());
    assert!(!RunTrigger::Routine.is_conversational());
    assert!(!RunTrigger::Created.is_conversational());
  }

  #[test]
  fn a_failure_with_a_fix_offers_the_fix_instead_of_a_retry() {
    assert_eq!(
      (
        RunFailure::Auth.recovery(),
        RunFailure::Auth.offers_retry(),
        RunFailure::Rate.offers_retry()
      ),
      (Some(RunErrorRecovery::Connection), false, true)
    );
  }

  #[test]
  fn failures_round_trip_through_their_stored_text() {
    for failure in RunFailure::ALL {
      assert_eq!(failure.as_ref().parse::<RunFailure>().expect("a stored failure"), failure);
    }
  }
}
