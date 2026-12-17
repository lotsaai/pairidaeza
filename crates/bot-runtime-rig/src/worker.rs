use std::{
  collections::HashMap,
  mem,
  sync::Arc,
  time::{Duration, Instant},
};

use bot_runtime::{
  Access, BotId, BotMessage, Claimed, ConnectionId, Error, EventKind, HeldModel, Host, LockedThread, MessageId, MessageStore, ModelStart,
  ModelUsage, NewRun, Page, Result, Run, RunFailure, RunId, RunStore, Session, Settings, SteeringStore, ThreadEvent, TranscriptEntry, Work,
  WorkerId,
};
use futures_util::{StreamExt, TryStreamExt};
use jiff::Timestamp;
use protocol::{RunState, RunTrigger, ThinkingLevel};
use uuid::Uuid;

use crate::{
  conversations::StoreOf,
  provider::{Connections, Providers},
  rules,
  run::Run as ModelRun,
  runtime::RigRuntime,
  schedule::ScheduleTools,
  sign_in::Lapse,
  turn::{Reply, RunEnd, RunEvent, RunInput, RunRequest, RunStream},
  wire::{Hosted, Said},
};

struct Calling {
  provider: String,
  model: String,
  thinking: Option<ThinkingLevel>,
  connection: Option<ConnectionId>,
  backup: bool,
}

const LEASE: Duration = Duration::from_secs(300);

const HISTORY_LIMIT: u32 = 50;

const HEARTBEAT: Duration = Duration::from_secs(60);

pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(1);

const RETRY_DELAY: Duration = Duration::from_secs(1);

const TRANSIENT_EVENTS: [EventKind; 2] = [EventKind::Progress, EventKind::Thinking];

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

const RETRIES_MAX: u64 = 8;

const RETRY_PAUSE_MAX: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Settle {
  Completed,
  WaitingInput,
  Failed(RunFailure),
  Retry(RunFailure, Timestamp),
}

struct Progress<'a, H: Host> {
  runtime: &'a RigRuntime<H>,
  run: &'a Claimed,
  unsent: String,
  sent: Instant,
}

impl<H: Host> Progress<'_, H> {
  async fn grow(&mut self, text: &str) -> Result<()> {
    self.unsent.push_str(text);
    if self.sent.elapsed() >= PROGRESS_INTERVAL {
      self.send().await?;
    }
    Ok(())
  }

  async fn send(&mut self) -> Result<()> {
    if self.unsent.is_empty() {
      return Ok(());
    }
    let text = mem::take(&mut self.unsent);
    let mut session = self.runtime.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    RigRuntime::<H>::lock_run_thread(&work, self.run).await?;
    RigRuntime::<H>::renew(&work, self.run).await?;
    let run = &self.run.run;
    let progress = ThreadEvent::Progress {
      run: run.id(),
      bot: *run.bot(),
      text,
    };
    RigRuntime::<H>::log(&work, run.thread(), Some(run.id()), &progress).await?;
    work.commit().await.hosted()?;
    self.sent = Instant::now();
    Ok(())
  }
}

impl<H: Host> RigRuntime<H> {
  async fn lock_run_thread<S: StoreOf<H>>(store: &S, run: &Claimed) -> Result<LockedThread> {
    store.lock_thread(run.run.thread()).await.hosted()?.ok_or(Error::LeaseLost)
  }

  async fn renew<S: StoreOf<H>>(store: &S, run: &Claimed) -> Result<()> {
    if store.renew(&run.run, LEASE).await.hosted()? {
      Ok(())
    } else {
      Err(Error::LeaseLost)
    }
  }

  async fn woken(&self, timeout: Duration) {
    tokio::time::timeout(timeout, self.wake.notified()).await.unwrap_or_default();
  }

  /// Claims, for a new worker under a new fence, a due run that a person's message started, else the oldest due run; records the
  /// attempt and starts it. `None` when no run is due.
  ///
  /// # Errors
  /// Returns the host's failure, or a lost lease when the run was taken over before it started.
  pub async fn claim(&self) -> Result<Option<Claimed>> {
    self.claim_for(WorkerId::from(Uuid::now_v7())).await
  }

  async fn claim_for(&self, owner: WorkerId) -> Result<Option<Claimed>> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    let waiting = Self::statuses(rules::is_waiting_on_user);
    let claimed = [RunState::Leased, RunState::Running];
    let first: Vec<RunTrigger> = rules::TRIGGERS
      .into_iter()
      .filter(|trigger| rules::is_conversational(*trigger))
      .collect();
    let Some(run) = work.claim(owner, LEASE, &waiting, &claimed, &first).await.hosted()? else {
      return Ok(None);
    };
    work.record_attempt(&run.run).await.hosted()?;
    if !work.start(&run.run).await.hosted()? {
      return Err(Error::LeaseLost);
    }
    let running = ThreadEvent::Run {
      run: run.run.id(),
      bot: *run.run.bot(),
      status: run.run.status(),
      trigger: run.trigger,
      failure: None,
    };
    Self::log(&work, run.run.thread(), Some(run.run.id()), &running).await?;
    work.commit().await.hosted()?;
    Ok(Some(run))
  }

  async fn heartbeat(&self, run: &Claimed) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    Self::renew(&session, run).await
  }

  async fn record_model(&self, run: &Claimed, calling: Calling) -> Result<()> {
    let backup = calling.backup || matches!(run.model, Some(HeldModel::Resumed { .. }));
    let session = self.host.session().await.hosted()?;
    if session
      .record_model(
        &run.run,
        &calling.provider,
        &calling.model,
        calling.thinking,
        calling.connection,
        backup,
      )
      .await
      .hosted()?
    {
      Ok(())
    } else {
      Err(Error::LeaseLost)
    }
  }

  async fn record_usage(&self, run: &Claimed, usage: &ModelUsage) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    if session.record_usage(&run.run, usage).await.hosted()? {
      Ok(())
    } else {
      Err(Error::LeaseLost)
    }
  }

  async fn thinking(&self, run: &Claimed) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    let thinking = ThreadEvent::Thinking {
      run: run.run.id(),
      bot: *run.run.bot(),
    };
    Self::log(&session, run.run.thread(), Some(run.run.id()), &thinking).await
  }

  async fn settle_failure<S: StoreOf<H>>(store: &S, run: &Claimed, failure: RunFailure) -> Result<Settle> {
    tracing::warn!(run = %run.run.id(), failure = failure.as_ref(), "a run failed");
    if let Some(routine) = &run.routine
      && failure != RunFailure::Internal
    {
      return Self::settle_routine_failure(store, run, routine, failure).await;
    }
    let retried = store.retried(run.run.id()).await.hosted()?;
    if !failure.is_transient() || retried >= RETRIES_MAX {
      return Ok(Settle::Failed(failure));
    }
    let exponent = u32::try_from(retried.min(6)).unwrap_or(6);
    let pause = Duration::from_secs(2_u64.pow(exponent)).min(RETRY_PAUSE_MAX);
    Ok(Settle::Retry(failure, Timestamp::now() + pause))
  }

  async fn fail(&self, run: &Claimed, failure: RunFailure) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let settle = Self::settle_failure(&session, run, failure).await?;
    let work = session.begin().await.hosted()?;
    let settled = async {
      let locked = Self::lock_run_thread(&work, run).await?;
      Self::settle(&work, &locked, run, settle).await
    };
    match settled.await {
      Ok(()) => {}
      Err(Error::LeaseLost) => return Ok(()),
      Err(error) => return Err(error),
    }
    work.commit().await.hosted()
  }

  async fn settle<S: StoreOf<H>>(store: &S, locked: &LockedThread, run: &Claimed, settle: Settle) -> Result<()> {
    let lease = *run.run.lease();
    let running = run.run.clone();
    let (settled, status, failure) = match settle {
      Settle::Completed => {
        let completed = running.complete();
        (store.complete(&completed, &lease).await.hosted()?, completed.status(), None)
      }
      Settle::WaitingInput => {
        let waiting = running.ask();
        (store.ask(&waiting, &lease).await.hosted()?, waiting.status(), None)
      }
      Settle::Failed(failure) => {
        let failed = running.fail(failure);
        (store.fail(&failed, &lease).await.hosted()?, failed.status(), Some(failure))
      }
      Settle::Retry(failure, wake_at) => {
        let queued = running.retry();
        (
          store.retry(&queued, &lease, failure, wake_at).await.hosted()?,
          queued.status(),
          None,
        )
      }
    };
    if !settled {
      return Err(Error::LeaseLost);
    }
    let (id, thread, bot) = (run.run.id(), run.run.thread(), run.run.bot());
    store.delete_run_events(id, &TRANSIENT_EVENTS).await.hosted()?;
    let changed = ThreadEvent::Run {
      run: id,
      bot: *bot,
      status,
      trigger: run.trigger,
      failure,
    };
    Self::log(store, thread, Some(id), &changed).await?;
    match (settle, &run.routine) {
      (Settle::Completed, Some(routine)) => Self::clear_routine_failures(store, routine).await?,
      (Settle::Failed(failure), Some(routine)) => Self::count_routine_failure(store, run, routine, failure).await?,
      _ => {}
    }
    match settle {
      Settle::Completed => store.forget_answered(id).await.hosted()?,
      Settle::Failed(_) => store.release_held(id, run.source).await.hosted()?,
      Settle::WaitingInput | Settle::Retry(..) => return Ok(()),
    }
    Self::continue_held(store, locked, bot).await
  }

  pub(crate) async fn continue_held<S: StoreOf<H>>(store: &S, thread: &LockedThread, bot: &BotId) -> Result<()> {
    if store.busy(&thread.id, bot, &Self::statuses(rules::holds_queue)).await.hosted()? {
      return Ok(());
    }
    let Some(held) = store.oldest_held(&thread.id, bot).await.hosted()? else {
      return Ok(());
    };
    let next = NewRun {
      run: Run::new(RunId::from(Uuid::now_v7()), thread, *bot),
      person: &held.person,
      trigger: RunTrigger::Resume,
      source: Some(held.message),
      prompt: None,
      may_stay_silent: false,
      retry_of: None,
      fired: None,
      pin: None,
    };
    if Self::queue(store, &next).await? {
      store.assign_held(next.run.id(), &thread.id, bot, &held.person).await.hosted()?;
    }
    Ok(())
  }

  async fn cancel_claimed(&self, run: &Claimed) -> Result<()> {
    let mut session = self.host.session().await.hosted()?;
    let work = session.begin().await.hosted()?;
    Self::lock_run_thread(&work, run).await?;
    let cancelled = run.run.clone().cancel();
    if !work.cancel(&cancelled, run.run.lease()).await.hosted()? {
      return Err(Error::LeaseLost);
    }
    let changed = ThreadEvent::Run {
      run: cancelled.id(),
      bot: *cancelled.bot(),
      status: cancelled.status(),
      trigger: run.trigger,
      failure: None,
    };
    Self::log(&work, cancelled.thread(), Some(cancelled.id()), &changed).await?;
    work.commit().await.hosted()
  }

  pub(crate) async fn worker(&self) {
    let owner = WorkerId::from(Uuid::now_v7());
    loop {
      let pause = match self.work_once(owner).await {
        Ok(true) => continue,
        Ok(false) => self.idle_pause(),
        Err(error) => {
          tracing::error!(%error, "claiming a run failed");
          RETRY_DELAY
        }
      };
      self.woken(pause).await;
    }
  }

  /// Fires one due routine, then claims one due run for a new worker and runs its turn. Answers whether there was either.
  ///
  /// # Errors
  /// Returns the host's failure to fire the routine, to claim the run or to fail it.
  pub async fn run_due(&self) -> Result<bool> {
    self.work_once(WorkerId::from(Uuid::now_v7())).await
  }

  async fn work_once(&self, owner: WorkerId) -> Result<bool> {
    let fired = self.fire_due().await?;
    let Some(run) = self.claim_for(owner).await? else {
      return Ok(fired);
    };
    match self.turn(&run).await {
      Ok(()) | Err(Error::LeaseLost) => {}
      Err(error) => {
        tracing::warn!(run = %run.run.id(), %error, "a run's turn failed");
        let failure = match error {
          Error::ModelRequired => RunFailure::ModelRequired,
          _ => RunFailure::Internal,
        };
        self.fail(&run, failure).await?;
      }
    }
    Ok(true)
  }

  async fn turn(&self, run: &Claimed) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    let caller = session.caller(&run.person).await.hosted()?.ok_or(Error::NotFound)?;
    let thread = run.run.thread();
    if session.reach(&caller, thread).await.hosted()?.is_none() {
      drop(session);
      return self.cancel_claimed(run).await;
    }
    let bot = session.bot(&caller, run.run.bot()).await.hosted()?.ok_or(Error::NotFound)?;
    let models = match session.models(&run.person, &run.space, &bot, run.model.as_ref()).await.hosted()? {
      ModelStart::Ready { model, backups, held } => {
        if held && !Providers::knows(&model) {
          drop(session);
          return self.fail(run, RunFailure::UnknownModel).await;
        }
        [model].into_iter().chain(backups).collect()
      }
      ModelStart::Refused(failure) => {
        drop(session);
        return self.fail(run, failure).await;
      }
    };
    if run.trigger != RunTrigger::Routine {
      session.take_held(&run.run).await.hosted()?;
    }
    let members = session.members(thread).await.hosted()?;
    let group = !members.is_empty();
    let prompt = if rules::is_conversational(run.trigger) {
      None
    } else {
      session.prompt(run).await.hosted()?
    };
    let input = match prompt {
      Some(prompt) => RunInput::Prompt(prompt),
      None => {
        let names: HashMap<BotId, String> = members.into_iter().map(|member| (member.bot, member.name)).collect();
        let page = Page {
          before: None,
          limit: HISTORY_LIMIT,
        };
        let entries: Vec<TranscriptEntry> = session.transcript(thread, page).try_collect().await.hosted()?;
        RunInput::Thread(entries.into_iter().rev().map(|entry| Said(entry).heard(&names)).collect())
      }
    };
    drop(session);
    let request = RunRequest {
      bot,
      trigger: run.trigger,
      group,
      input,
      models,
      may_stay_silent: run.may_stay_silent,
    };
    let connections = Connections {
      host: Arc::clone(&self.host),
      person: run.person,
      lapse: Lapse::default(),
    };
    let model_run = ModelRun::new(request, connections);
    let model_run = if rules::schedules_work(run.trigger) {
      model_run.with_tools(ScheduleTools::new(self.clone(), caller, *run.run.bot(), *thread))
    } else {
      model_run
    };
    self.pass_on(run, model_run.stream()).await
  }

  async fn pass_on(&self, run: &Claimed, mut events: RunStream) -> Result<()> {
    let mut progress = Progress {
      runtime: self,
      run,
      unsent: String::new(),
      sent: Instant::now(),
    };
    let mut beats = tokio::time::interval(HEARTBEAT);
    beats.tick().await;
    loop {
      let event = tokio::select! {
        _ = beats.tick() => {
          if self.heartbeat(run).await.is_err() {
            return Err(Error::LeaseLost);
          }
          continue;
        }
        event = events.next() => event,
      };
      match event {
        Some(RunEvent::Calling {
          provider,
          model,
          thinking,
          connection,
          backup,
        }) => {
          let calling = Calling {
            provider,
            model,
            thinking,
            connection,
            backup,
          };
          self.record_model(run, calling).await?;
        }
        Some(RunEvent::Used(usage)) => self.record_usage(run, &usage).await?,
        Some(RunEvent::Thinking) => self.thinking(run).await?,
        Some(RunEvent::Text(text)) => progress.grow(&text).await?,
        Some(RunEvent::Ended(end)) => {
          progress.send().await?;
          return self.finish(run, end).await;
        }
        None => {
          let end = RunEnd::Failed {
            failure: RunFailure::Internal,
            reply: Reply::default(),
          };
          return self.finish(run, end).await;
        }
      }
    }
  }

  /// Writes the reply of a claimed run once and settles the run in the same unit of work: completed, waiting when the reply asks a
  /// question, or failed. What arrived before a failure stays in the transcript, marked as cut short, and fails the run for good; a
  /// failure with nothing to show is tried again when it may pass.
  ///
  /// # Errors
  /// Returns a lost lease, and nothing written, when another worker took the run over or a person stopped it; or the host's failure.
  pub async fn finish(&self, run: &Claimed, end: RunEnd) -> Result<()> {
    let id = MessageId::from(Uuid::now_v7());
    let mut session = self.host.session().await.hosted()?;
    let (reply, partial, settle) = match end {
      RunEnd::Completed(reply) => (reply, false, Settle::Completed),
      RunEnd::Asked(reply) => (reply, false, Settle::WaitingInput),
      RunEnd::Failed { failure, reply } if !reply.blocks.is_empty() => (reply, true, Settle::Failed(failure)),
      RunEnd::Failed { failure, reply } => (reply, true, Self::settle_failure(&session, run, failure).await?),
    };
    let work = session.begin().await.hosted()?;
    let locked = Self::lock_run_thread(&work, run).await?;
    Self::renew(&work, run).await?;
    if !reply.blocks.is_empty() {
      let written = BotMessage {
        id,
        thread: run.run.thread(),
        space: &run.space,
        bot: run.run.bot(),
        run: Some(run.run.id()),
        blocks: &reply.blocks,
        tool_history: &reply.tools,
        partial,
      };
      if !work.write_reply(&written).await.hosted()? {
        return Err(Error::NotFound);
      }
      Self::log(&work, run.run.thread(), Some(run.run.id()), &ThreadEvent::Message { message: id }).await?;
    }
    Self::settle(&work, &locked, run, settle).await?;
    work.commit().await.hosted()
  }
}
