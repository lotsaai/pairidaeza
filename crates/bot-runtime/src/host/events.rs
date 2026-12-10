use futures_core::Stream;

use super::HostTypes;
use crate::{EventKind, Logged, RunId, ThreadEvent, ThreadId};

/// Each thread's event log. The host seals the words an event carries.
pub trait EventStore: HostTypes {
  /// Appends `event`, of `run` when it belongs to one, to the log of `thread`, under the thread's next cursor. Followers are signalled
  /// when the unit of work commits. Answers the event's cursor; `None` when the thread does not exist.
  fn append(
    &self,
    thread: &ThreadId,
    run: Option<RunId>,
    event: &ThreadEvent,
  ) -> impl Future<Output = Result<Option<i64>, Self::Error>> + Send;

  /// Deletes the events of `run` whose kind is one of `kinds`.
  fn delete_run_events(&self, run: RunId, kinds: &[EventKind]) -> impl Future<Output = Result<(), Self::Error>> + Send;

  /// At most `limit` events of the log of `thread` after the cursor `after`, in cursor order. The stream ends early when the reader
  /// stops polling it.
  fn events_after(&self, thread: &ThreadId, after: i64, limit: u32) -> impl Stream<Item = Result<Logged, Self::Error>> + Send;

  /// The cursor of the newest event of the log of `thread`: 0 before its first event. `None` when the thread does not exist.
  fn cursor(&self, thread: &ThreadId) -> impl Future<Output = Result<Option<i64>, Self::Error>> + Send;
}
