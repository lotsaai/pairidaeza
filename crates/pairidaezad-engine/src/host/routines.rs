use bot_runtime::{BotId, BotRun, Fire, ModelPin, PersonId, Routine, RoutineId, RoutineRun, RoutineStore, RunFailure, RunId, Schedule};
use deadpool_postgres::GenericClient;
use jiff::Timestamp;
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, Keyring, Location};
use pairidaezad_storage::{
  CancelRoutineRuns, ClaimDueRoutine, DeleteRoutine, GetRoutine, InsertRoutine, ListBotRoutines, ListRoutineRuns, PauseRoutine,
  RecordRoutineFailure, RecordRoutineFire, ResetRoutineFailures, UpdateRoutine,
};
use protocol::RunState;
use uuid::Uuid;

use super::{PostgresStore, SealedText, Texts, spelling};
use crate::{
  Error, Result,
  credentials::{thinking_level, thinking_text},
};

/// A routine's instruction, sealed under its space's keyring.
static INSTRUCTION: FieldSpec = FieldSpec::new(EntityKind::from_static("routines"), FieldName::from_static("instruction"));

/// Where a routine's instruction is stored, which is what it is sealed to: the routine `routine_id` of `thread_id` in `space_id`, each
/// as its text.
pub(crate) struct RoutineRow {
  space_id: String,
  routine_id: String,
  thread_id: String,
}

impl RoutineRow {
  /// The row of the routine `routine_id` replying in `thread_id`, sealed under the keyring of `space_id`.
  pub(crate) fn new(space_id: Uuid, routine_id: Uuid, thread_id: Uuid) -> Self {
    Self {
      space_id: space_id.to_string(),
      routine_id: routine_id.to_string(),
      thread_id: thread_id.to_string(),
    }
  }

  /// Where the routine's instruction is stored.
  pub(crate) fn instruction(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Space(&self.space_id),
      field: &INSTRUCTION,
      row_id: &self.routine_id,
      owner: &self.thread_id,
    }
  }
}

/// A routine as its row stores it, its instruction still sealed.
struct StoredRoutine {
  id: Uuid,
  space_id: Uuid,
  bot_id: Uuid,
  thread_id: Uuid,
  created_by: Uuid,
  name: String,
  instruction: Vec<u8>,
  crons: Vec<String>,
  timezone: String,
  active: bool,
  next_run_at: Option<Timestamp>,
  last_run_at: Option<Timestamp>,
  failures: i32,
  paused_at: Option<Timestamp>,
  revision: i64,
  model_provider: Option<String>,
  model_id: Option<String>,
  thinking_level: Option<String>,
}

/// Builds a [`StoredRoutine`] from a generated row type with the routine columns.
macro_rules! stored_routine {
  ($row:expr) => {{
    let row = $row;
    StoredRoutine {
      id: row.id,
      space_id: row.space_id,
      bot_id: row.bot_id,
      thread_id: row.thread_id,
      created_by: row.created_by,
      name: row.name,
      instruction: row.instruction,
      crons: row.crons,
      timezone: row.timezone,
      active: row.active,
      next_run_at: row.next_run_at,
      last_run_at: row.last_run_at,
      failures: row.failures,
      paused_at: row.paused_at,
      revision: row.revision,
      model_provider: row.model_provider,
      model_id: row.model_id,
      thinking_level: row.thinking_level,
    }
  }};
}

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// Seals a routine's instruction to its row.
  async fn seal_instruction(&self, routine: &Routine) -> Result<Vec<u8>> {
    let row = RoutineRow::new(*routine.space.as_ref(), *routine.id.as_ref(), *routine.thread.as_ref());
    Ok(
      self
        .cipher
        .seal(&row.instruction(), &SealedText::new(routine.instruction.clone()))
        .await?,
    )
  }

  /// A stored routine, its instruction opened and its schedule parsed.
  async fn open_routine(&self, stored: StoredRoutine) -> Result<Routine> {
    let row = RoutineRow::new(stored.space_id, stored.id, stored.thread_id);
    let instruction: SealedText = self.cipher.open(&row.instruction(), stored.instruction).await?;
    let model = match (stored.model_provider, stored.model_id) {
      (Some(provider), Some(model)) => Some(ModelPin {
        provider,
        model,
        thinking: thinking_level(stored.thinking_level)?,
      }),
      _ => None,
    };
    Ok(Routine {
      id: RoutineId::from(stored.id),
      space: stored.space_id.into(),
      bot: stored.bot_id.into(),
      thread: stored.thread_id.into(),
      creator: PersonId::from(stored.created_by),
      name: stored.name,
      instruction: instruction.0,
      schedule: Schedule::new(&stored.crons, &stored.timezone)?,
      active: stored.active,
      next_run_at: stored.next_run_at,
      last_run_at: stored.last_run_at,
      failures: u32::try_from(stored.failures)?,
      paused_at: stored.paused_at,
      revision: u64::try_from(stored.revision)?,
      model,
    })
  }
}

impl<C: GenericClient + Send + Sync> RoutineStore for PostgresStore<C> {
  async fn insert(&self, routine: &Routine) -> Result<()> {
    let instruction = self.seal_instruction(routine).await?;
    let crons: Vec<String> = routine.schedule.crons().map(str::to_owned).collect();
    let thinking = routine.model.as_ref().map(|pin| thinking_text(pin.thinking)).transpose()?.flatten();
    InsertRoutine::builder()
      .id(*routine.id.as_ref())
      .bot_id(*routine.bot.as_ref())
      .thread_id(*routine.thread.as_ref())
      .created_by(*routine.creator.as_ref())
      .name(&routine.name)
      .instruction(&instruction)
      .crons(&crons)
      .timezone(routine.schedule.zone())
      .active(routine.active)
      .next_run_at(routine.next_run_at.as_ref())
      .last_run_at(routine.last_run_at.as_ref())
      .failures(i32::try_from(routine.failures)?)
      .paused_at(routine.paused_at.as_ref())
      .revision(i64::try_from(routine.revision)?)
      .space_id(*routine.space.as_ref())
      .model_provider(routine.model.as_ref().map(|pin| pin.provider.as_str()))
      .model_id(routine.model.as_ref().map(|pin| pin.model.as_str()))
      .thinking_level(thinking.as_deref())
      .build()
      .query_opt(&self.client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(())
  }

  async fn update(&self, routine: &Routine) -> Result<bool> {
    let instruction = self.seal_instruction(routine).await?;
    let crons: Vec<String> = routine.schedule.crons().map(str::to_owned).collect();
    let thinking = routine.model.as_ref().map(|pin| thinking_text(pin.thinking)).transpose()?.flatten();
    let updated = UpdateRoutine::builder()
      .name(&routine.name)
      .instruction(&instruction)
      .crons(&crons)
      .timezone(routine.schedule.zone())
      .active(routine.active)
      .next_run_at(routine.next_run_at.as_ref())
      .failures(i32::try_from(routine.failures)?)
      .paused_at(routine.paused_at.as_ref())
      .model_provider(routine.model.as_ref().map(|pin| pin.provider.as_str()))
      .model_id(routine.model.as_ref().map(|pin| pin.model.as_str()))
      .thinking_level(thinking.as_deref())
      .id(*routine.id.as_ref())
      .revision(i64::try_from(routine.revision)?)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(updated.is_some())
  }

  async fn delete(&self, routine: &RoutineId) -> Result<bool> {
    let deleted = DeleteRoutine::builder()
      .id(*routine.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(deleted.is_some())
  }

  async fn routine(&self, routine: &RoutineId) -> Result<Option<Routine>> {
    let Some(row) = GetRoutine::builder().id(*routine.as_ref()).build().query_opt(&self.client).await? else {
      return Ok(None);
    };
    self.open_routine(stored_routine!(row)).await.map(Some)
  }

  async fn routines(&self, bot: &BotId) -> Result<Vec<Routine>> {
    let rows = ListBotRoutines::builder()
      .bot_id(*bot.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    let mut routines = Vec::with_capacity(rows.len());
    for row in rows {
      routines.push(self.open_routine(stored_routine!(row)).await?);
    }
    Ok(routines)
  }

  async fn claim_due(&self, now: Timestamp, active: &[RunState]) -> Result<Option<Fire>> {
    let statuses = Texts::from(active);
    let Some(row) = ClaimDueRoutine::builder()
      .now(&now)
      .statuses(&statuses.0)
      .build()
      .query_opt(&self.client)
      .await?
    else {
      return Ok(None);
    };
    let routine = self.open_routine(stored_routine!(row)).await?;
    let slot = routine.next_run_at.ok_or(Error::NotFound)?;
    Ok(Some(Fire { routine, slot }))
  }

  async fn record_fire(&self, fire: &Fire, next: Option<Timestamp>) -> Result<bool> {
    let recorded = RecordRoutineFire::builder()
      .slot(&fire.slot)
      .next_run_at(next.as_ref())
      .id(*fire.routine.id.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(recorded.is_some())
  }

  async fn record_failure(&self, routine: &RoutineId, failure: RunFailure) -> Result<Option<u32>> {
    let row = RecordRoutineFailure::builder()
      .failure(Some(failure.as_ref()))
      .id(*routine.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row.map(|row| Ok(u32::try_from(row.failures)?)).transpose()
  }

  async fn reset_failures(&self, routine: &RoutineId) -> Result<bool> {
    let reset = ResetRoutineFailures::builder()
      .id(*routine.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(reset.is_some())
  }

  async fn pause(&self, routine: &RoutineId, at: Timestamp) -> Result<bool> {
    let paused = PauseRoutine::builder()
      .paused_at(&at)
      .id(*routine.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(paused.is_some())
  }

  async fn cancel_runs(&self, routine: &RoutineId, statuses: &[RunState]) -> Result<Vec<BotRun>> {
    let statuses = Texts::from(statuses);
    let cancelled = CancelRoutineRuns::builder()
      .routine_id(*routine.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_many(&self.client)
      .await?;
    Ok(
      cancelled
        .into_iter()
        .map(|run| BotRun {
          id: RunId::from(run.id),
          bot: run.bot_id.into(),
        })
        .collect(),
    )
  }

  async fn history(&self, routine: &RoutineId, before: Option<RunId>, limit: u32) -> Result<Vec<RoutineRun>> {
    let rows = ListRoutineRuns::builder()
      .routine_id(*routine.as_ref())
      .before(before.map(|run| *run.as_ref()))
      .page_limit(i64::from(limit))
      .build()
      .query_many(&self.client)
      .await?;
    rows
      .into_iter()
      .map(|row| {
        Ok(RoutineRun {
          run: RunId::from(row.id),
          status: spelling::parse_status(&row.status)?,
          failure: row
            .error_kind
            .as_deref()
            .map(str::parse::<RunFailure>)
            .transpose()
            .map_err(Error::UnknownRunValue)?,
          slot: row.slot_at,
          late: row.late,
          first_message: row.first_message_id.map(Into::into),
        })
      })
      .collect()
  }
}
