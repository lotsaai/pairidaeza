use protocol::{RunState, RunTrigger};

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

pub(crate) const TRIGGERS: [RunTrigger; 5] = [
  RunTrigger::User,
  RunTrigger::Routine,
  RunTrigger::Resume,
  RunTrigger::Reaction,
  RunTrigger::Created,
];

pub(crate) fn is_working(status: RunState) -> bool {
  matches!(status, RunState::Queued | RunState::Leased | RunState::Running)
}

pub(crate) fn is_waiting_on_user(status: RunState) -> bool {
  matches!(status, RunState::WaitingInput | RunState::WaitingTakeover)
}

pub(crate) fn holds_queue(status: RunState) -> bool {
  matches!(
    status,
    RunState::Queued | RunState::Leased | RunState::Running | RunState::WaitingTakeover
  )
}

pub(crate) fn is_active(status: RunState) -> bool {
  is_working(status) || is_waiting_on_user(status)
}

pub(crate) fn is_conversational(trigger: RunTrigger) -> bool {
  !matches!(trigger, RunTrigger::Routine | RunTrigger::Created)
}

pub(crate) fn is_retryable(trigger: RunTrigger) -> bool {
  is_conversational(trigger)
}

/// Routines do not reschedule themselves, and an introduction learns what the bot is for before it schedules anything.
pub(crate) fn schedules_work(trigger: RunTrigger) -> bool {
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
