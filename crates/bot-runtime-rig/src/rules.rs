//! The rules of a run over protocol's statuses and triggers: which runs work, wait, hold a thread's queue or show in the chat, and
//! which take steering or may be run again.

use protocol::{RunState, RunTrigger};

/// Every status.
pub(crate) const STATUSES: [RunState; 8] = [
  RunState::Queued,
  RunState::Leased,
  RunState::Running,
  RunState::WaitingInput,
  RunState::WaitingTakeover,
  RunState::Completed,
  RunState::Failed,
  RunState::Cancelled,
];

/// Every trigger.
pub(crate) const TRIGGERS: [RunTrigger; 5] = [
  RunTrigger::User,
  RunTrigger::Routine,
  RunTrigger::Resume,
  RunTrigger::Reaction,
  RunTrigger::Created,
];

/// Whether the bot is working on the run, which the chat shows as working.
pub(crate) fn is_working(status: RunState) -> bool {
  matches!(status, RunState::Queued | RunState::Leased | RunState::Running)
}

/// Whether the run waits on its person: an answer or a computer handed back.
pub(crate) fn is_waiting_on_user(status: RunState) -> bool {
  matches!(status, RunState::WaitingInput | RunState::WaitingTakeover)
}

/// Whether a run in this status holds its thread's queue for its bot: a message then steers it or waits for it.
pub(crate) fn holds_queue(status: RunState) -> bool {
  matches!(
    status,
    RunState::Queued | RunState::Leased | RunState::Running | RunState::WaitingTakeover
  )
}

/// Whether the chat shows the run, working or waiting on its person.
pub(crate) fn is_active(status: RunState) -> bool {
  is_working(status) || is_waiting_on_user(status)
}

/// Whether the run's turn is part of its thread's conversation, so a person's message sent while it works steers it. A routine's or
/// a creation's turn carries its own prompt; a message sent meanwhile waits for a run of its own.
pub(crate) fn is_conversational(trigger: RunTrigger) -> bool {
  !matches!(trigger, RunTrigger::Routine | RunTrigger::Created)
}

/// Whether a failed run of this trigger may be run again from the chat: a reply to people, not a routine or an introduction.
pub(crate) fn is_retryable(trigger: RunTrigger) -> bool {
  is_conversational(trigger)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn only_conversational_runs_take_steering() {
    assert!(is_conversational(RunTrigger::User));
    assert!(!is_conversational(RunTrigger::Routine));
    assert!(!is_conversational(RunTrigger::Created));
  }
}
