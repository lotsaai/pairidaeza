//! A bot's run of one turn, as a state machine the compiler checks: each state is its own type, and a transition consumes the run in
//! one state and returns it in the next, so a run that is not running cannot complete and a settled run cannot move at all.
//!
//! The host persists each transition under the run's fence: a write names the fence it holds, and a worker whose lease another
//! worker took over holds an older fence and writes nothing.

use std::{
  fmt::{self, Display, Formatter},
  time::SystemTime,
};

use uuid::Uuid;

use crate::{BotId, MessageId, ThreadId};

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

/// A worker's hold on a running run until `expires_at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
  /// The worker holding the run.
  pub owner: WorkerId,
  /// The fence of the claim.
  pub fence: Fence,
  /// When another worker may take the run over.
  pub expires_at: SystemTime,
}

impl Lease {
  /// Whether another worker may take the run over at `now`.
  #[must_use]
  pub fn expired(&self, now: SystemTime) -> bool {
    self.expires_at <= now
  }
}

/// Why a run failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
  /// The provider refused the key.
  Credential,
  /// The provider is over its rate or quota.
  RateLimit,
  /// The provider or network failed.
  Provider,
  /// The model returned nothing usable.
  Output,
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
pub struct WaitingInput {
  ask: MessageId,
}

/// A run that finished its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completed;

/// A run that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
  kind: FailureKind,
}

/// A run someone stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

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

  /// A queued run as stored, claimed `fence` times before.
  #[must_use]
  pub fn restore(id: RunId, thread: ThreadId, bot: BotId, fence: Fence) -> Self {
    Self {
      id,
      thread,
      bot,
      fence,
      state: Queued,
    }
  }

  /// `owner` claims the run until `expires_at`, under the next fence.
  #[must_use]
  pub fn claim(self, owner: WorkerId, expires_at: SystemTime) -> Run<Running> {
    let fence = self.fence.next();
    Run {
      fence,
      ..self.into_state(Running {
        lease: Lease { owner, fence, expires_at },
      })
    }
  }

  /// Someone stopped the run before a worker took it.
  #[must_use]
  pub fn cancel(self) -> Run<Cancelled> {
    self.into_state(Cancelled)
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

  /// The holder keeps the run until `expires_at`, under the same fence.
  #[must_use]
  pub fn renew(self, expires_at: SystemTime) -> Self {
    let lease = Lease {
      expires_at,
      ..self.state.lease
    };
    self.into_state(Running { lease })
  }

  /// `owner` takes over a run whose lease expired at `now`, under the next fence; `None` while the lease holds.
  #[must_use]
  pub fn take_over(self, owner: WorkerId, now: SystemTime, expires_at: SystemTime) -> Option<Self> {
    if !self.state.lease.expired(now) {
      return None;
    }
    let fence = self.fence.next();
    Some(Run {
      fence,
      ..self.into_state(Running {
        lease: Lease { owner, fence, expires_at },
      })
    })
  }

  /// The bot asked the person `ask` and waits for the answer.
  #[must_use]
  pub fn ask(self, ask: MessageId) -> Run<WaitingInput> {
    self.into_state(WaitingInput { ask })
  }

  /// The bot finished its turn.
  #[must_use]
  pub fn complete(self) -> Run<Completed> {
    self.into_state(Completed)
  }

  /// The turn failed.
  #[must_use]
  pub fn fail(self, kind: FailureKind) -> Run<Failed> {
    self.into_state(Failed { kind })
  }

  /// Someone stopped the run while it worked.
  #[must_use]
  pub fn cancel(self) -> Run<Cancelled> {
    self.into_state(Cancelled)
  }
}

impl Run<WaitingInput> {
  /// A run waiting on `ask` as stored.
  #[must_use]
  pub fn restore(id: RunId, thread: ThreadId, bot: BotId, fence: Fence, ask: MessageId) -> Self {
    Self {
      id,
      thread,
      bot,
      fence,
      state: WaitingInput { ask },
    }
  }

  /// The question the run waits on.
  #[must_use]
  pub fn ask(&self) -> MessageId {
    self.state.ask
  }

  /// The person answered: the run waits for a worker again.
  #[must_use]
  pub fn answer(self) -> Run<Queued> {
    self.into_state(Queued)
  }

  /// Someone stopped the run while it waited.
  #[must_use]
  pub fn cancel(self) -> Run<Cancelled> {
    self.into_state(Cancelled)
  }
}

impl Run<Failed> {
  /// Why the run failed.
  #[must_use]
  pub fn kind(&self) -> FailureKind {
    self.state.kind
  }
}

#[cfg(test)]
mod tests {
  use std::time::Duration;

  use super::*;

  fn queued() -> Run<Queued> {
    Run::new(
      RunId::from(Uuid::now_v7()),
      ThreadId::from("t".to_owned()),
      BotId::from("b".to_owned()),
    )
  }

  fn worker() -> WorkerId {
    WorkerId::from(Uuid::now_v7())
  }

  #[test]
  fn each_claim_takes_a_newer_fence() {
    let now = SystemTime::UNIX_EPOCH;
    let first = queued().claim(worker(), now);
    let second = first
      .take_over(worker(), now, now + Duration::from_secs(60))
      .expect("the lease expired");
    assert!(second.fence() > Fence::default().next());
  }

  #[test]
  fn a_held_lease_cannot_be_taken_over() {
    let now = SystemTime::UNIX_EPOCH;
    let running = queued().claim(worker(), now + Duration::from_secs(60));
    assert!(running.take_over(worker(), now, now + Duration::from_secs(120)).is_none());
  }

  #[test]
  fn renewing_keeps_the_fence() {
    let now = SystemTime::UNIX_EPOCH;
    let running = queued().claim(worker(), now);
    let fence = running.fence();
    assert_eq!(running.renew(now + Duration::from_secs(60)).fence(), fence);
  }

  #[test]
  fn an_answered_run_queues_with_its_fence_so_the_next_claim_is_newer() {
    let now = SystemTime::UNIX_EPOCH;
    let ask = MessageId::from(Uuid::now_v7());
    let running = queued().claim(worker(), now);
    let claimed = running.fence();
    let resumed = running.ask(ask).answer().claim(worker(), now);
    assert!(resumed.fence() > claimed);
  }
}
