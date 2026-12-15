//! Routines as the application calls them: each operation names its bot, routine or run as the API's text, and the bot runtime the
//! engine hosts does the work.

use bot_runtime::{
  BotId, Error as RuntimeError, ModelPin, Routine, RoutineDraft, RoutineId, RoutineRun, Routines, RunFailure, RunId, Schedule, ThreadId,
};
use jiff::Timestamp;
use protocol::{
  CreateRoutine, ROUTINE_RUNS_PAGE_DEFAULT, Routine as WireRoutine, RoutineRun as WireRun, RoutineRunsQuery, RunState, SaveRoutine,
  ThinkingLevel,
};
use uuid::Uuid;

use crate::{Engine, Error, Identity, Result, host::PostgresHost};

impl<R: Routines<Host = PostgresHost>> Engine<R> {
  /// The routines of a bot of a space the caller is a member of, oldest first.
  ///
  /// # Errors
  /// Returns not found for a bot the caller does not reach, or a database or decryption error.
  pub async fn routines(&self, caller: &Identity, bot_id: &str) -> Result<Vec<WireRoutine>> {
    let bot: BotId = bot_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.routines(caller, &bot).await?.into_iter().map(wire).collect())
  }

  /// Create a routine of a bot the caller reaches, replying in the bot's own chat or the group the request names.
  ///
  /// # Errors
  /// Returns a schedule error for a cron pattern or time zone that cannot be read; not found for a bot or chat the caller does not
  /// reach; an invalid relationship for a group the bot is not in; the routine limit; or a database or encryption error.
  pub async fn create_routine(&self, caller: &Identity, bot_id: &str, request: CreateRoutine) -> Result<WireRoutine> {
    let bot: BotId = bot_id.parse().map_err(Error::UnknownId)?;
    let thread = match request.thread_id {
      Some(thread) => thread.parse().map_err(Error::UnknownId)?,
      None => ThreadId::from(bot),
    };
    let model = match (request.model_provider, request.model_id) {
      (Some(provider), Some(model)) => Some(ModelPin {
        provider,
        model,
        thinking: request.thinking_level,
      }),
      (None, None) if request.thinking_level.is_some() => return Err(Error::RoutineThinkingWithoutModel),
      (None, None) => None,
      _ => return Err(Error::RoutineModelHalf),
    };
    if let Some(model) = &model {
      self.check_routine_model(caller, model).await?;
    }
    let draft = draft(
      request.name,
      request.instruction,
      &request.crons,
      &request.timezone,
      request.active,
      model,
    )?;
    // A person's routines repeat: a single date is set from chat, by a bot; the person may still edit or pause it here.
    if draft.schedule.is_once() {
      return Err(RuntimeError::ScheduleOnce.into());
    }
    Ok(wire(self.runtime.create_routine(caller, &bot, &thread, draft).await?))
  }

  /// A routine the caller reaches.
  ///
  /// # Errors
  /// Returns not found for a routine the caller does not reach, or a database or decryption error.
  pub async fn routine(&self, caller: &Identity, routine_id: &str) -> Result<WireRoutine> {
    let routine: RoutineId = routine_id.parse().map_err(Error::UnknownId)?;
    Ok(wire(self.runtime.routine(caller, &routine).await?))
  }

  /// Replace what a person set on a routine the caller reaches, while it is still at the request's revision.
  ///
  /// # Errors
  /// Returns a schedule error; not found; a routine conflict carrying the routine as it is now when it changed since the revision;
  /// the routine limit or a creator who left its space when turning it on; or a database or encryption error.
  pub async fn save_routine(&self, caller: &Identity, routine_id: &str, request: SaveRoutine) -> Result<WireRoutine> {
    let routine: RoutineId = routine_id.parse().map_err(Error::UnknownId)?;
    let current = self.runtime.routine(caller, &routine).await?.model;
    let model = routine_model(current.as_ref(), request.model_provider, request.model_id, request.thinking_level)?;
    let changed = match (&model, &current) {
      (Some(next), Some(current)) => next.provider != current.provider || next.model != current.model,
      (next, current) => next.is_some() != current.is_some(),
    };
    if changed && let Some(model) = &model {
      self.check_routine_model(caller, model).await?;
    }
    let draft = draft(
      request.name,
      request.instruction,
      &request.crons,
      &request.timezone,
      request.active,
      model,
    )?;
    match self.runtime.update_routine(caller, &routine, request.revision, draft).await {
      Ok(saved) => Ok(wire(saved)),
      Err(RuntimeError::StaleRevision) => {
        let current = self.runtime.routine(caller, &routine).await?;
        Err(Error::RoutineConflict(Box::new(wire(current))))
      }
      Err(error) => Err(error.into()),
    }
  }

  /// Delete a routine the caller reaches, stopping its active run; its past runs keep their history.
  ///
  /// # Errors
  /// Returns not found, or a database error.
  pub async fn delete_routine(&self, caller: &Identity, routine_id: &str) -> Result<()> {
    let routine: RoutineId = routine_id.parse().map_err(Error::UnknownId)?;
    Ok(self.runtime.delete_routine(caller, &routine).await?)
  }

  /// Queue a run of a routine the caller reaches now, as `run_id`. Answers `false` when an earlier request queued that run already.
  ///
  /// # Errors
  /// Returns an invalid run identifier for one that is not a UUIDv7, not found, or a database or encryption error.
  pub async fn run_routine_now(&self, caller: &Identity, routine_id: &str, run_id: &str) -> Result<bool> {
    let routine: RoutineId = routine_id.parse().map_err(Error::UnknownId)?;
    let run = run(run_id)?;
    Ok(self.runtime.run_routine_now(caller, &routine, run).await?)
  }

  /// A page of the runs of a routine the caller reaches, newest first.
  ///
  /// # Errors
  /// Returns an invalid run identifier for a `before` that is not a UUIDv7, not found, or a database error.
  pub async fn routine_history(&self, caller: &Identity, routine_id: &str, query: RoutineRunsQuery) -> Result<Vec<WireRun>> {
    let routine: RoutineId = routine_id.parse().map_err(Error::UnknownId)?;
    let before = query.before.as_deref().map(run).transpose()?;
    let limit = query.limit.unwrap_or(ROUTINE_RUNS_PAGE_DEFAULT);
    let runs = self.runtime.routine_history(caller, &routine, before, limit).await?;
    Ok(runs.into_iter().map(entry).collect())
  }
}

/// What a person set, with its schedule read once.
fn draft(
  name: String,
  instruction: String,
  crons: &[String],
  timezone: &str,
  active: bool,
  model: Option<ModelPin>,
) -> Result<RoutineDraft> {
  Ok(RoutineDraft {
    name,
    instruction,
    schedule: Schedule::new(crons, timezone)?,
    active,
    model,
  })
}

/// The model a routine runs after a change that sets, clears or keeps each of its provider, model and thinking level: provider and model both set or both cleared; a thinking level only with a model, reset when the model changes
/// unless the change sets one.
fn routine_model(
  current: Option<&ModelPin>,
  provider: Option<Option<String>>,
  model: Option<Option<String>>,
  thinking: Option<Option<ThinkingLevel>>,
) -> Result<Option<ModelPin>> {
  let provider = provider.unwrap_or_else(|| current.map(|pin| pin.provider.clone()));
  let model = model.unwrap_or_else(|| current.map(|pin| pin.model.clone()));
  let (provider, model) = match (provider, model) {
    (Some(provider), Some(model)) => (provider, model),
    (None, None) if matches!(thinking, Some(Some(_))) => return Err(Error::RoutineThinkingWithoutModel),
    (None, None) => return Ok(None),
    _ => return Err(Error::RoutineModelHalf),
  };
  let kept = current.filter(|pin| pin.provider == provider && pin.model == model);
  let thinking = thinking.unwrap_or_else(|| kept.and_then(|pin| pin.thinking));
  Ok(Some(ModelPin { provider, model, thinking }))
}

/// A run identifier the client made: a UUIDv7.
fn run(text: &str) -> Result<RunId> {
  let uuid = Uuid::try_parse(text).map_err(|source| Error::InvalidRunId {
    id: text.to_owned(),
    source,
  })?;
  if uuid.get_version_num() != 7 {
    return Err(Error::RunIdVersion { id: text.to_owned() });
  }
  Ok(RunId::from(uuid))
}

fn instant(timestamp: Timestamp) -> String {
  timestamp.to_string()
}

fn wire(routine: Routine) -> WireRoutine {
  WireRoutine {
    id: routine.id.to_string(),
    bot_id: routine.bot.to_string(),
    thread_id: routine.thread.to_string(),
    creator_id: routine.creator.to_string(),
    name: routine.name,
    instruction: routine.instruction,
    crons: routine.schedule.crons().map(str::to_owned).collect(),
    timezone: routine.schedule.zone().to_owned(),
    active: routine.active,
    next_run_at: routine.next_run_at.map(instant),
    last_run_at: routine.last_run_at.map(instant),
    failures: routine.failures,
    paused_at: routine.paused_at.map(instant),
    revision: routine.revision,
    model_provider: routine.model.as_ref().map(|pin| pin.provider.clone()),
    model_id: routine.model.as_ref().map(|pin| pin.model.clone()),
    thinking_level: routine.model.and_then(|pin| pin.thinking),
  }
}

fn entry(run: RoutineRun) -> WireRun {
  WireRun {
    id: run.run.to_string(),
    status: run.status,
    // A routine's run is never offered again from the chat.
    error: (run.status == RunState::Failed).then(|| run.failure.unwrap_or(RunFailure::Internal).error(false)),
    slot_at: run.slot.map(instant),
    late: run.late,
    first_message_id: run.first_message.map(|message| message.to_string()),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn pin(provider: &str, model: &str, thinking: Option<ThinkingLevel>) -> ModelPin {
    ModelPin {
      provider: provider.into(),
      model: model.into(),
      thinking,
    }
  }

  #[test]
  fn a_routine_model_change_merges_with_the_saved_model_and_resets_thinking_when_the_model_changes() {
    let saved = pin("openai-compatible", "old-model", Some(ThinkingLevel::High));
    let kept = routine_model(Some(&saved), None, None, None).unwrap();
    let new_model = routine_model(Some(&saved), None, Some(Some("new-model".into())), None).unwrap();
    let new_with_thinking = routine_model(Some(&saved), None, Some(Some("new-model".into())), Some(Some(ThinkingLevel::Low))).unwrap();
    let cleared = routine_model(Some(&saved), Some(None), Some(None), None).unwrap();

    assert_eq!(kept, Some(saved.clone()));
    assert_eq!(new_model, Some(pin("openai-compatible", "new-model", None)));
    assert_eq!(
      new_with_thinking,
      Some(pin("openai-compatible", "new-model", Some(ThinkingLevel::Low)))
    );
    assert_eq!(cleared, None);
    assert!(matches!(
      routine_model(Some(&saved), None, Some(None), None),
      Err(Error::RoutineModelHalf)
    ));
    assert!(matches!(
      routine_model(None, None, None, Some(Some(ThinkingLevel::High))),
      Err(Error::RoutineThinkingWithoutModel)
    ));
  }
}
