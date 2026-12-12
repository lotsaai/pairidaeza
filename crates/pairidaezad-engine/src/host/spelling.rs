//! How protocol's run statuses, run triggers and message roles are spelled in the database, and back.

use protocol::{MessageRole, RunState, RunTrigger};

use crate::{Error, Result};

/// A run status as stored.
pub(super) fn status_text(status: RunState) -> &'static str {
  match status {
    RunState::Queued => "queued",
    RunState::Leased => "leased",
    RunState::Running => "running",
    RunState::WaitingInput => "waiting_input",
    RunState::WaitingTakeover => "waiting_takeover",
    RunState::Completed => "completed",
    RunState::Failed => "failed",
    RunState::Cancelled => "cancelled",
  }
}

/// A stored run status.
pub(super) fn parse_status(status: &str) -> Result<RunState> {
  Ok(match status {
    "queued" => RunState::Queued,
    "leased" => RunState::Leased,
    "running" => RunState::Running,
    "waiting_input" => RunState::WaitingInput,
    "waiting_takeover" => RunState::WaitingTakeover,
    "completed" => RunState::Completed,
    "failed" => RunState::Failed,
    "cancelled" => RunState::Cancelled,
    _ => return Err(Error::UnknownRunStatus { status: status.to_owned() }),
  })
}

/// A run trigger as stored.
pub(super) fn trigger_text(trigger: RunTrigger) -> &'static str {
  match trigger {
    RunTrigger::User => "user",
    RunTrigger::Routine => "routine",
    RunTrigger::Resume => "resume",
    RunTrigger::Reaction => "reaction",
    RunTrigger::Created => "created",
  }
}

/// A stored run trigger.
pub(super) fn parse_trigger(trigger: &str) -> Result<RunTrigger> {
  Ok(match trigger {
    "user" => RunTrigger::User,
    "routine" => RunTrigger::Routine,
    "resume" => RunTrigger::Resume,
    "reaction" => RunTrigger::Reaction,
    "created" => RunTrigger::Created,
    _ => {
      return Err(Error::UnknownRunTrigger {
        trigger: trigger.to_owned(),
      });
    }
  })
}

/// A message role as stored.
pub(crate) fn role_text(role: MessageRole) -> &'static str {
  match role {
    MessageRole::User => "user",
    MessageRole::Bot => "bot",
    MessageRole::System => "system",
  }
}

/// A stored message role.
pub(super) fn parse_role(role: &str) -> Result<MessageRole> {
  Ok(match role {
    "user" => MessageRole::User,
    "bot" => MessageRole::Bot,
    "system" => MessageRole::System,
    _ => return Err(Error::UnknownMessageRole { role: role.to_owned() }),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn statuses_and_triggers_round_trip_through_their_stored_text() {
    let statuses = [
      (RunState::Queued, "queued"),
      (RunState::Leased, "leased"),
      (RunState::Running, "running"),
      (RunState::WaitingInput, "waiting_input"),
      (RunState::WaitingTakeover, "waiting_takeover"),
      (RunState::Completed, "completed"),
      (RunState::Failed, "failed"),
      (RunState::Cancelled, "cancelled"),
    ];
    for (status, text) in statuses {
      assert_eq!(status_text(status), text);
      assert_eq!(parse_status(text).expect("a stored status"), status);
    }
    let triggers = [
      (RunTrigger::User, "user"),
      (RunTrigger::Routine, "routine"),
      (RunTrigger::Resume, "resume"),
      (RunTrigger::Reaction, "reaction"),
      (RunTrigger::Created, "created"),
    ];
    for (trigger, text) in triggers {
      assert_eq!(trigger_text(trigger), text);
      assert_eq!(parse_trigger(text).expect("a stored trigger"), trigger);
    }
    assert!(matches!(parse_status("paused"), Err(Error::UnknownRunStatus { status }) if status == "paused"));
    assert!(matches!(parse_trigger("timer"), Err(Error::UnknownRunTrigger { trigger }) if trigger == "timer"));
  }

  #[test]
  fn roles_round_trip_through_their_stored_text() {
    for (role, text) in [
      (MessageRole::User, "user"),
      (MessageRole::Bot, "bot"),
      (MessageRole::System, "system"),
    ] {
      assert_eq!(role_text(role), text);
      assert_eq!(parse_role(text).expect("a stored role"), role);
    }
    assert!(matches!(parse_role("admin"), Err(Error::UnknownMessageRole { role }) if role == "admin"));
  }
}
