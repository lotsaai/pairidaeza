use std::{sync::PoisonError, time::Duration};

use bot_runtime::{
  Access, BotId, BotMessage, CANCELLABLE, Claimed, Error, Host, MessageId, NewRun, Result, Routine, RoutineDraft, RoutineId, RoutineRun,
  RoutineStore, Routines, RunFailure, RunId, Schedule, Session, Settings, ThreadEvent, ThreadId, ThreadStore, Work,
};
use jiff::Timestamp;
use protocol::{MessageBlock, RunState, RunTrigger, TextBlock};
use uuid::Uuid;

use crate::{
  conversations::StoreOf,
  rules,
  runtime::RigRuntime,
  wire::Hosted,
  worker::{POLL_INTERVAL, Settle},
};

const ROUTINES_MAX: usize = 50;

const ROUTINE_RETRY_PAUSE: Duration = Duration::from_secs(12 * 60);

const ROUTINE_RETRY_WINDOW: Duration = Duration::from_secs(30 * 60);

const FAILURES_TO_PAUSE: u32 = 5;

impl<H: Host> Routines for RigRuntime<H> {
  async fn create_routine(&self, caller: &H::Caller, bot: &BotId, thread: &ThreadId, draft: RoutineDraft) -> Result<Routine> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let reach = work.reach(caller, thread).await.hosted()?.ok_or(Error::NotFound)?;
    work.bot(caller, bot).await.hosted()?.ok_or(Error::NotFound)?;
    let own = work.lock_thread(&ThreadId::from(*bot)).await.hosted()?.ok_or(Error::NotFound)?;
    if own.space != reach.space || (*thread != own.id && !work.members(thread).await.hosted()?.iter().any(|member| member.bot == *bot)) {
      return Err(Error::InvalidRelationship);
    }
    if draft.active {
      Self::within_limit(&work, bot, None).await?;
    }
    let next_run_at = if draft.active {
      Some(Self::first_slot(&draft.schedule)?)
    } else {
      None
    };
    let routine = Routine {
      id: RoutineId::from(Uuid::now_v7()),
      space: reach.space,
      bot: *bot,
      thread: *thread,
      creator: reach.person,
      name: draft.name,
      instruction: draft.instruction,
      schedule: draft.schedule,
      active: draft.active,
      next_run_at,
      last_run_at: None,
      failures: 0,
      paused_at: None,
      revision: 0,
      model: draft.model,
    };
    work.insert(&routine).await.hosted()?;
    work.commit().await.hosted()?;
    self.expect_due(next_run_at);
    Ok(routine)
  }

  async fn update_routine(&self, caller: &H::Caller, routine: &RoutineId, revision: u64, draft: RoutineDraft) -> Result<Routine> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let current = Self::reached(&work, caller, routine).await?;
    if current.revision != revision {
      return Err(Error::StaleRevision);
    }
    let turning_on = draft.active && !current.active;
    if turning_on {
      let creator = work.caller(&current.creator).await.hosted()?;
      let member = match creator {
        Some(creator) => work.reach_space(&creator, &current.space).await.hosted()?.is_some(),
        None => false,
      };
      if !member {
        return Err(Error::CreatorNotMember);
      }
      work
        .lock_thread(&ThreadId::from(current.bot))
        .await
        .hosted()?
        .ok_or(Error::NotFound)?;
      Self::within_limit(&work, &current.bot, Some(current.id)).await?;
    }
    let same_schedule = current.schedule.zone() == draft.schedule.zone() && current.schedule.crons().eq(draft.schedule.crons());
    let next_run_at = match (draft.active, current.active && same_schedule) {
      (false, _) => None,
      (true, true) => current.next_run_at,
      (true, false) => Some(Self::first_slot(&draft.schedule)?),
    };
    let (failures, paused_at) = if turning_on {
      (0, None)
    } else {
      (current.failures, current.paused_at)
    };
    let updated = Routine {
      name: draft.name,
      instruction: draft.instruction,
      schedule: draft.schedule,
      active: draft.active,
      next_run_at,
      failures,
      paused_at,
      model: draft.model,
      ..current
    };
    if !work.update(&updated).await.hosted()? {
      return Err(Error::StaleRevision);
    }
    work.commit().await.hosted()?;
    self.expect_due(next_run_at);
    Ok(Routine {
      revision: revision.saturating_add(1),
      ..updated
    })
  }

  async fn delete_routine(&self, caller: &H::Caller, routine: &RoutineId) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let current = Self::reached(&work, caller, routine).await?;
    let thread = work.lock_thread(&current.thread).await.hosted()?.ok_or(Error::NotFound)?;
    let stopped = work.cancel_runs(&thread, routine, CANCELLABLE).await.hosted()?;
    for run in &stopped {
      let changed = ThreadEvent::Run {
        run: run.id,
        bot: run.bot,
        status: RunState::Cancelled,
        trigger: RunTrigger::Routine,
        failure: None,
      };
      Self::log(&work, &thread.id, Some(run.id), &changed).await?;
    }
    if !work.delete(routine).await.hosted()? {
      return Err(Error::NotFound);
    }
    if !stopped.is_empty() {
      Self::continue_held(&work, &thread, &current.bot).await?;
    }
    work.commit().await.hosted()
  }

  async fn routines(&self, caller: &H::Caller, bot: &BotId) -> Result<Vec<Routine>> {
    let session = self.host.session().await.hosted()?;
    session.bot(caller, bot).await.hosted()?.ok_or(Error::NotFound)?;
    session.routines(bot).await.hosted()
  }

  async fn routine(&self, caller: &H::Caller, routine: &RoutineId) -> Result<Routine> {
    let session = self.host.session().await.hosted()?;
    Self::reached(&session, caller, routine).await
  }

  async fn run_routine_now(&self, caller: &H::Caller, routine: &RoutineId, run: RunId) -> Result<bool> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let current = Self::reached(&work, caller, routine).await?;
    let thread = work.lock_thread(&current.thread).await.hosted()?.ok_or(Error::NotFound)?;
    let now = NewRun::routine(run, &thread, &current, None);
    if !Self::queue(&work, &now).await? {
      return Ok(false);
    }
    work.commit().await.hosted()?;
    Ok(true)
  }

  async fn routine_history(&self, caller: &H::Caller, routine: &RoutineId, before: Option<RunId>, limit: u32) -> Result<Vec<RoutineRun>> {
    let session = self.host.session().await.hosted()?;
    Self::reached(&session, caller, routine).await?;
    session.history(routine, before, limit).await.hosted()
  }
}

impl<H: Host> RigRuntime<H> {
  async fn reached<S: StoreOf<H>>(store: &S, caller: &H::Caller, routine: &RoutineId) -> Result<Routine> {
    let found = store.routine(routine).await.hosted()?.ok_or(Error::NotFound)?;
    store.reach_space(caller, &found.space).await.hosted()?.ok_or(Error::NotFound)?;
    Ok(found)
  }

  fn first_slot(schedule: &Schedule) -> Result<Timestamp> {
    schedule.next_after(Timestamp::now())?.ok_or(Error::SchedulePassed)
  }

  async fn within_limit<S: StoreOf<H>>(store: &S, bot: &BotId, except: Option<RoutineId>) -> Result<()> {
    let active = store
      .routines(bot)
      .await
      .hosted()?
      .iter()
      .filter(|routine| routine.active && Some(routine.id) != except)
      .count();
    if active >= ROUTINES_MAX {
      return Err(Error::RoutineLimit { max: ROUTINES_MAX });
    }
    Ok(())
  }

  /// Claims one due routine, queues its run for the slot it is due at, as its creator, and records the fire with its next slot,
  /// counted from the later of that slot and now so that slots missed meanwhile fire no run. Answers whether a routine was due.
  ///
  /// # Errors
  /// Returns the host's failure, or a schedule that names no next slot.
  pub async fn fire_due(&self) -> Result<bool> {
    let now = Timestamp::now();
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let Some(fire) = work.claim_due(now, &Self::statuses(rules::is_active)).await.hosted()? else {
      return Ok(false);
    };
    let routine = &fire.routine;
    let thread = work.lock_thread(&routine.thread).await.hosted()?.ok_or(Error::NotFound)?;
    let run = NewRun::routine(RunId::from(Uuid::now_v7()), &thread, routine, Some(fire.slot));
    Self::queue(&work, &run).await?;
    let next = if routine.schedule.is_once() {
      None
    } else {
      routine.schedule.next_after(fire.slot.max(now))?
    };
    if !work.record_fire(&fire, next).await.hosted()? {
      return Ok(false);
    }
    work.commit().await.hosted()?;
    self.expect_due(next);
    Ok(true)
  }

  fn expect_due(&self, at: Option<Timestamp>) {
    let Some(at) = at else {
      return;
    };
    let mut due = self.due.lock().unwrap_or_else(PoisonError::into_inner);
    *due = Some(due.map_or(at, |known| known.min(at)));
  }

  pub(crate) fn idle_pause(&self) -> Duration {
    let now = Timestamp::now();
    let mut due = self.due.lock().unwrap_or_else(PoisonError::into_inner);
    match *due {
      Some(at) if at > now => Duration::try_from(at.duration_since(now)).map_or(POLL_INTERVAL, |left| left.min(POLL_INTERVAL)),
      Some(_) => {
        *due = None;
        Duration::ZERO
      }
      None => POLL_INTERVAL,
    }
  }

  pub(crate) async fn settle_routine_failure<S: StoreOf<H>>(
    store: &S,
    run: &Claimed,
    routine: &RoutineId,
    failure: RunFailure,
  ) -> Result<Settle> {
    if !failure.is_transient() || store.retried(run.run.id()).await.hosted()? > 0 {
      return Ok(Settle::Failed(failure));
    }
    let now = Timestamp::now();
    let next = store.routine(routine).await.hosted()?.and_then(|found| found.next_run_at);
    if next.is_some_and(|next| next <= now + ROUTINE_RETRY_WINDOW) {
      return Ok(Settle::Failed(failure));
    }
    Ok(Settle::Retry(failure, now + ROUTINE_RETRY_PAUSE))
  }

  pub(crate) async fn count_routine_failure<S: StoreOf<H>>(
    store: &S,
    run: &Claimed,
    routine: &RoutineId,
    failure: RunFailure,
  ) -> Result<()> {
    if failure == RunFailure::Internal {
      return Ok(());
    }
    let Some(failures) = store.record_failure(routine, failure).await.hosted()? else {
      return Ok(());
    };
    if failures < FAILURES_TO_PAUSE {
      return Ok(());
    }
    let Some(found) = store.routine(routine).await.hosted()? else {
      return Ok(());
    };
    if !found.active || !store.pause(routine, Timestamp::now()).await.hosted()? {
      return Ok(());
    }
    let id = MessageId::from(Uuid::now_v7());
    let blocks = [MessageBlock::Text(TextBlock {
      text: format!(
        "The routine “{}” is paused: its last {FAILURES_TO_PAUSE} runs failed the same way. Turn it on again to resume it.",
        found.name
      ),
    })];
    let note = BotMessage {
      id,
      thread: run.run.thread(),
      space: &run.space,
      bot: run.run.bot(),
      run: None,
      blocks: &blocks,
      tool_history: &[],
      partial: false,
    };
    if !store.write_reply(&note).await.hosted()? {
      return Err(Error::NotFound);
    }
    Self::log(store, run.run.thread(), None, &ThreadEvent::Message { message: id }).await
  }

  pub(crate) async fn clear_routine_failures<S: StoreOf<H>>(store: &S, routine: &RoutineId) -> Result<()> {
    if let Some(found) = store.routine(routine).await.hosted()?
      && found.failures > 0
      && found.paused_at.is_none()
    {
      store.reset_failures(routine).await.hosted()?;
    }
    Ok(())
  }
}
