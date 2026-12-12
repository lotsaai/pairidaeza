use protocol::{RunState, RunTrigger};

use crate::{BotId, MessageId, RunFailure, RunId};

/// An entry of a thread's event log: what changed in the thread, in the order the changes committed. Followers of the thread read
/// the log after their cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadEvent {
  /// A message was written or changed.
  Message {
    /// The message.
    message: MessageId,
  },
  /// A run changed status.
  Run {
    /// The run.
    run: RunId,
    /// The bot whose run it is.
    bot: BotId,
    /// The status it reached.
    status: RunState,
    /// What started it.
    trigger: RunTrigger,
    /// Why it failed, for a run that failed.
    failure: Option<RunFailure>,
  },
  /// A run's reply grew.
  Progress {
    /// The run.
    run: RunId,
    /// The bot whose run it is.
    bot: BotId,
    /// The text the reply grew by.
    text: String,
  },
  /// A run's bot is thinking.
  Thinking {
    /// The run.
    run: RunId,
    /// The bot whose run it is.
    bot: BotId,
  },
  /// The thread was cleared.
  Cleared,
}

/// The kind of a thread event, for a write that selects events by kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
  /// A [`ThreadEvent::Message`].
  Message,
  /// A [`ThreadEvent::Run`].
  Run,
  /// A [`ThreadEvent::Progress`].
  Progress,
  /// A [`ThreadEvent::Thinking`].
  Thinking,
  /// A [`ThreadEvent::Cleared`].
  Cleared,
}

/// An event with its cursor in its thread's log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logged {
  /// The event's place in the log; every later event has a greater one.
  pub cursor: i64,
  /// The event.
  pub event: ThreadEvent,
}
