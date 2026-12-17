use jiff::Timestamp;
use protocol::RunState;

use super::{BotRun, HostTypes, LockedThread};
use crate::{BotId, Fire, Routine, RoutineId, RoutineRun, RunFailure, RunId};

/// The host's routines. A routine row is its own timer: a worker claims a due routine by its `next_run_at`, queues its run and writes
/// its next slot in one unit of work.
pub trait RoutineStore: HostTypes {
  /// Stores a new routine, with its instruction sealed.
  fn insert(&self, routine: &Routine) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// Replaces a stored routine with `routine` when the stored revision is still `routine.revision`, and raises the stored revision by
  /// one. `false`, and nothing written, when the routine is gone or another update came first.
  fn update(&self, routine: &Routine) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Deletes a routine; its past runs keep their history with no routine. `false` when it is gone.
  fn delete(&self, routine: &RoutineId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// The routine `routine`, with its instruction opened. `None` when it does not exist.
  fn routine(&self, routine: &RoutineId) -> impl Future<Output = Result<Option<Routine>, Self::Error>> + Send;

  /// The routines of `bot`, oldest first.
  fn routines(&self, bot: &BotId) -> impl Future<Output = Result<Vec<Routine>, Self::Error>> + Send;

  /// Claims one active routine whose `next_run_at` is at or before `now` and that has no run in one of `active`, by a compare-and-set
  /// on that `next_run_at`; a SQL host locks the row and its thread `FOR UPDATE SKIP LOCKED`, so a routine another unit of work holds
  /// is skipped, not waited for. Answers the routine and its slot. `None` when no routine is due.
  fn claim_due(&self, now: Timestamp, active: &[RunState]) -> impl Future<Output = Result<Option<Fire>, Self::Error>> + Send;

  /// Records a claimed fire, in the unit of work that queued its run through `RunStore::queue`: its slot becomes `last_run_at`, and
  /// `next` becomes `next_run_at`; with no `next`, as after a one-shot schedule's only slot, the routine turns off. `false` when the
  /// routine is gone or its `next_run_at` is no longer the fire's slot.
  fn record_fire(&self, fire: &Fire, next: Option<Timestamp>) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Counts one more failed fire of `routine` in a row, failing with `failure`: the count grows while the same failure repeats and
  /// starts again at one with another. Answers the count. `None` when the routine is gone.
  fn record_failure(&self, routine: &RoutineId, failure: RunFailure) -> impl Future<Output = Result<Option<u32>, Self::Error>> + Send;

  /// Clears the failed fires of `routine` and its pause. `false` when the routine is gone.
  fn reset_failures(&self, routine: &RoutineId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Turns `routine` off after its fires kept failing, paused at `at`, with no next slot. `false` when the routine is gone.
  fn pause(&self, routine: &RoutineId, at: Timestamp) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Stops every run of `routine` in its locked `thread` whose status is one of `statuses`, with their running attempts and their
  /// tasks, releasing their leases and wake times, under no lease. Answers the runs it stopped.
  fn cancel_runs(
    &self,
    thread: &LockedThread,
    routine: &RoutineId,
    statuses: &[RunState],
  ) -> impl Future<Output = Result<Vec<BotRun>, Self::Error>> + Send;

  /// A page of the runs of `routine`, newest first: at most `limit`, those before the run `before` when it is given.
  fn history(
    &self,
    routine: &RoutineId,
    before: Option<RunId>,
    limit: u32,
  ) -> impl Future<Output = Result<Vec<RoutineRun>, Self::Error>> + Send;
}
