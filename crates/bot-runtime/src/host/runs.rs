use std::time::Duration;

use jiff::Timestamp;
use protocol::{RunState, RunTrigger, ThinkingLevel};

use super::{HeldModel, HostTypes, LockedThread, ModelPin};
use crate::{
  BotId, Cancelled, Completed, ConnectionId, Failed, Lease, MessageId, PersonId, Queued, Routine, RoutineId, Run, RunFailure, RunId,
  Running, SpaceId, ThreadId, WaitingInput, WorkerId,
};

/// A run to queue, with the task it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRun<'a> {
  /// The run, never claimed: its identifier, its thread and its bot.
  pub run: Run<Queued>,
  /// The person the run works for.
  pub person: &'a PersonId,
  /// What starts it.
  pub trigger: RunTrigger,
  /// The message it answers; at most one run answers a message.
  pub source: Option<MessageId>,
  /// The task's own prompt, for a run that reads no thread.
  pub prompt: Option<&'a str>,
  /// Whether a reply that says nothing is not a failure.
  pub may_stay_silent: bool,
  /// The run it tries again; at most one run tries a run again.
  pub retry_of: Option<RunId>,
  /// The routine it fires, with the slot; only [`NewRun::routine`] sets it, so a run with a routine is always a routine's run.
  pub fired: Option<FiredRoutine>,
  /// The model it is pinned to instead of following its bot: a routine's model, or the model of the pinned run it tries again.
  pub pin: Option<&'a ModelPin>,
}

impl<'a> NewRun<'a> {
  /// The run `id` of `routine`, in its locked `thread`, as its creator, told the routine's instruction, on the routine's model when it
  /// has one, for the slot `slot`; `None` for a run started by hand.
  #[must_use]
  pub fn routine(id: RunId, thread: &LockedThread, routine: &'a Routine, slot: Option<Timestamp>) -> Self {
    Self {
      run: Run::new(id, thread, routine.bot),
      person: &routine.creator,
      trigger: RunTrigger::Routine,
      source: None,
      prompt: Some(&routine.instruction),
      may_stay_silent: false,
      retry_of: None,
      fired: Some(FiredRoutine { routine: routine.id, slot }),
      pin: routine.model.as_ref(),
    }
  }
}

/// What one model call of a run used, as the provider counted it; a figure the provider did not report is `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelUsage {
  /// Every input token, cached ones included.
  pub input_tokens: Option<u64>,
  /// Every output token, reasoning included.
  pub output_tokens: Option<u64>,
  /// Input and output together.
  pub total_tokens: Option<u64>,
  /// The part of the input read from the provider's cache.
  pub cached_tokens: Option<u64>,
  /// What the call cost in US dollars, when its whole cost is known.
  pub cost_usd: Option<f64>,
}

/// The routine a queued run fires, and its slot. Built only by [`NewRun::routine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiredRoutine {
  routine: RoutineId,
  slot: Option<Timestamp>,
}

impl FiredRoutine {
  /// The routine.
  #[must_use]
  pub fn routine(&self) -> RoutineId {
    self.routine
  }

  /// The slot it fires for; at most one run fires a routine's slot. `None` for a run started by hand.
  #[must_use]
  pub fn slot(&self) -> Option<Timestamp> {
    self.slot
  }
}

/// A run a worker claimed, with what its turn reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claimed {
  /// The run, under the claim's lease.
  pub run: Run<Running>,
  /// The space of its thread.
  pub space: SpaceId,
  /// The person it works for.
  pub person: PersonId,
  /// What started it.
  pub trigger: RunTrigger,
  /// The message it answers.
  pub source: Option<MessageId>,
  /// Whether a reply that says nothing is not a failure.
  pub may_stay_silent: bool,
  /// The routine it fires, for a routine's run.
  pub routine: Option<RoutineId>,
  /// The model it is held to; `None` follows its bot.
  pub model: Option<HeldModel>,
}

/// A run as a chat shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSummary {
  /// The run.
  pub id: RunId,
  /// Its thread.
  pub thread: ThreadId,
  /// Its bot.
  pub bot: BotId,
  /// Its status.
  pub status: RunState,
  /// What started it.
  pub trigger: RunTrigger,
  /// Why it failed last, while it has failed.
  pub failure: Option<RunFailure>,
}

/// A run as a space's Activity lists it, with what it was asked opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityRun {
  /// The run.
  pub id: RunId,
  /// Its thread.
  pub thread: ThreadId,
  /// Its bot.
  pub bot: BotId,
  /// The bot's name.
  pub bot_name: String,
  /// The group's name, for a run in a group thread.
  pub group_name: Option<String>,
  /// Its status.
  pub status: RunState,
  /// What started it.
  pub trigger: RunTrigger,
  /// What it was asked: its routine's instruction for a routine's run, else the words of the message it answers; empty when it has
  /// neither, as a bot's introduction.
  pub prompt: String,
  /// When it last changed: when it settled, for a settled run.
  pub changed_at: Timestamp,
}

/// A run someone asks to try again, with what decides whether it may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetryableRun {
  /// Its bot.
  pub bot: BotId,
  /// Its status.
  pub status: RunState,
  /// What started it.
  pub trigger: RunTrigger,
  /// The person it works for.
  pub person: PersonId,
  /// Whether a person wrote in the thread after the run was queued.
  pub answered: bool,
  /// The model it was pinned to, which a run trying it again keeps.
  pub pin: Option<ModelPin>,
}

/// The run that wrote a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageRun {
  /// The person the run works for.
  pub person: PersonId,
  /// Its status.
  pub status: RunState,
}

/// The question a person's run waits on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingAsk {
  /// The bot of the waiting run.
  pub bot: BotId,
  /// The message that asks the question.
  pub ask: MessageId,
}

/// A run and its bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotRun {
  /// The run.
  pub id: RunId,
  /// Its bot.
  pub bot: BotId,
}

/// The host's tasks, runs and their attempts. A write of a running run's turn names the run's lease and changes nothing once a newer
/// claim took the run over or a person stopped it; such a write answers `false`.
pub trait RunStore: HostTypes {
  /// Whether `bot` has a run in `thread` whose status is one of `statuses`.
  fn busy(&self, thread: &ThreadId, bot: &BotId, statuses: &[RunState]) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Opens a task, with its prompt sealed, and queues its run, in a thread this unit of work locked. `false`, and no run stored, when
  /// a run already answers its source message or already tries again the run it tries again.
  fn queue(&self, run: &NewRun<'_>) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Claims one due run for `worker`, for `lease`, under the run's next fence, and clears its failure and wake time. Due are: a queued
  /// run with no wake time or one that passed; a run in one of `waiting` whose wake time passed; a run in one of `expired` whose lease
  /// expired. Runs one of `first` started come first, then the oldest. A run or thread another unit of work holds is skipped, not
  /// waited for. The stored status is leased until [`Self::start`]. `None` when no run is due.
  fn claim(
    &self,
    worker: WorkerId,
    lease: Duration,
    waiting: &[RunState],
    expired: &[RunState],
    first: &[RunTrigger],
  ) -> impl Future<Output = Result<Option<Claimed>, Self::Error>> + Send;

  /// Records the attempt of a claim, and marks the attempts of earlier claims that never finished as lost.
  fn record_attempt(&self, run: &Run<Running>) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Starts a claimed run, keeping the time it first started. `false` when its lease is lost.
  fn start(&self, run: &Run<Running>) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Extends a running run's lease by `lease` from now. `false` when its lease is lost.
  fn renew(&self, run: &Run<Running>, lease: Duration) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Records the model a running run calls, how hard it thinks, the person's connection it calls it on and whether the run moved to it
  /// from the model its turn started on. `false` when its lease is lost.
  fn record_model(
    &self,
    run: &Run<Running>,
    provider: &str,
    model: &str,
    thinking: Option<ThinkingLevel>,
    connection: Option<ConnectionId>,
    backup: bool,
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Records one model call of a running run, on the model [`RunStore::record_model`] recorded last. `false` when its lease is lost.
  fn record_usage(&self, run: &Run<Running>, usage: &ModelUsage) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// How many attempts of a run failed in a way worth trying again.
  fn retried(&self, run: RunId) -> impl Future<Output = Result<u64, Self::Error>> + Send;

  /// A claimed run's task prompt, opened. `None` when its task has none.
  fn prompt(&self, run: &Claimed) -> impl Future<Output = Result<Option<String>, Self::Error>> + Send;

  /// Settles a run that ran under `lease` as completed, with its attempt and its task, and releases the lease. `false` when the lease
  /// is lost.
  fn complete(&self, run: &Run<Completed>, lease: &Lease) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Settles a run that ran under `lease` as waiting on its question, with its attempt, keeping its task open, and releases the lease.
  /// `false` when the lease is lost.
  fn ask(&self, run: &Run<WaitingInput>, lease: &Lease) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Settles a run that ran under `lease` as failed for good, with its failure, its attempt and its task, and releases the lease.
  /// `false` when the lease is lost.
  fn fail(&self, run: &Run<Failed>, lease: &Lease) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Queues again, due at `wake_at`, a run that ran under `lease` and failed with `failure` in a way worth trying again, marks its
  /// attempt as retried, keeps its task open, and releases the lease. `false` when the lease is lost.
  fn retry(
    &self,
    run: &Run<Queued>,
    lease: &Lease,
    failure: RunFailure,
    wake_at: Timestamp,
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Stops a run that ran under `lease`, with its attempt and its task, and releases the lease. `false` when the lease is lost.
  fn cancel(&self, run: &Run<Cancelled>, lease: &Lease) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Stops every run of the locked `thread` whose status is one of `statuses`, with their running attempts and their tasks, releasing
  /// their leases and wake times, under no lease. Answers the runs it stopped.
  fn cancel_thread(&self, thread: &LockedThread, statuses: &[RunState]) -> impl Future<Output = Result<Vec<BotRun>, Self::Error>> + Send;

  /// Queues again the run of the locked `thread` that wrote the question `ask` and waits on its answer, when `person` is the person it
  /// works for; a bot's introduction becomes that person's conversation. Answers the run. `None` when no such run waits.
  fn resume_answered(
    &self,
    thread: &LockedThread,
    ask: MessageId,
    person: &PersonId,
  ) -> impl Future<Output = Result<Option<BotRun>, Self::Error>> + Send;

  /// The run that wrote the message `message` of `thread`. `None` when no run wrote it.
  fn message_run(&self, thread: &ThreadId, message: MessageId) -> impl Future<Output = Result<Option<MessageRun>, Self::Error>> + Send;

  /// The question `person`'s run in `thread` waits on: the newest message of their run that waits on its person's answer. `None` when
  /// none waits.
  fn waiting_ask(&self, thread: &ThreadId, person: &PersonId) -> impl Future<Output = Result<Option<WaitingAsk>, Self::Error>> + Send;

  /// Whether `bot` has a run of `thread` started by a reaction, not stopped, queued within `cooldown`.
  fn recent_reaction(&self, thread: &ThreadId, bot: &BotId, cooldown: Duration) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// The runs of `thread` whose status is one of `statuses`, oldest first.
  fn runs(&self, thread: &ThreadId, statuses: &[RunState]) -> impl Future<Output = Result<Vec<RunSummary>, Self::Error>> + Send;

  /// The newest run of `thread`. `None` when it has none.
  fn newest_run(&self, thread: &ThreadId) -> impl Future<Output = Result<Option<RunSummary>, Self::Error>> + Send;

  /// The run `run` of `thread`, to try it again. `None` when the thread has no such run.
  fn retryable(&self, thread: &ThreadId, run: RunId) -> impl Future<Output = Result<Option<RetryableRun>, Self::Error>> + Send;

  /// The runs of every thread of `space` whose status is one of `statuses`, oldest first.
  fn space_runs(&self, space: &SpaceId, statuses: &[RunState]) -> impl Future<Output = Result<Vec<RunSummary>, Self::Error>> + Send;

  /// When the latest run of `space` whose status is one of `statuses` settled. `None` before the first.
  fn last_settled(&self, space: &SpaceId, statuses: &[RunState]) -> impl Future<Output = Result<Option<Timestamp>, Self::Error>> + Send;

  /// The runs of `space` whose status is one of `statuses`, newest change first.
  fn active_runs(&self, space: &SpaceId, statuses: &[RunState]) -> impl Future<Output = Result<Vec<ActivityRun>, Self::Error>> + Send;

  /// Each thread's latest run of `space` whose status is one of `statuses`, latest settled first, for the `limit` threads that settled
  /// last.
  fn recent_runs(
    &self,
    space: &SpaceId,
    statuses: &[RunState],
    limit: u32,
  ) -> impl Future<Output = Result<Vec<ActivityRun>, Self::Error>> + Send;
}
