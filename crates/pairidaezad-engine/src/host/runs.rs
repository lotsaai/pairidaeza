use std::time::Duration;

use bot_runtime::{
  BotId, BotRun, Cancelled, Claimed, Completed, Failed, Fence, Lease, MessageId, MessageRun, NewRun, PersonId, Queued, RetryableRun,
  RoutineId, Run, RunFailure, RunId, RunStatus, RunStore, RunSummary, RunTrigger, Running, SpaceId, ThreadId, WaitingAsk, WaitingInput,
  WorkerId,
};
use deadpool_postgres::GenericClient;
use jiff::Timestamp;
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  CancelRun, CancelThreadRuns, ClaimRun, CountRetriedAttempts, GetBusyRun, GetMessageRun, GetNewestRun, GetRecentReactionRun, GetRun,
  GetTaskPrompt, GetWaitingAsk, InsertAttempt, InsertRun, InsertTask, ListSpaceRuns, ListThreadRuns, LockThread, RecordRunModel,
  RenewLease, ResumeAnsweredRun, SettleRun, StartRun,
};
use protocol::ThinkingLevel;
use uuid::Uuid;

use super::{PostgresStore, Texts};
use crate::{Error, Result};

/// A task's own prompt, sealed under its space's keyring.
static PROMPT: FieldSpec = FieldSpec::new(EntityKind::from_static("tasks"), FieldName::from_static("prompt"));

/// Sealed text, as its plaintext.
pub(crate) type SealedText = JsonEncoded<String>;

/// Where a task's prompt is stored, which is what it is sealed to: the task `task_id` of `thread_id` in `space_id`, each as its text.
pub(crate) struct TaskRow {
  space_id: String,
  task_id: String,
  thread_id: String,
}

impl TaskRow {
  /// The row of the task `task_id` of `thread_id`, sealed under the keyring of `space_id`.
  pub(crate) fn new(space_id: Uuid, task_id: Uuid, thread_id: Uuid) -> Self {
    Self {
      space_id: space_id.to_string(),
      task_id: task_id.to_string(),
      thread_id: thread_id.to_string(),
    }
  }

  /// Where the task's prompt is stored.
  pub(crate) fn prompt(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Space(&self.space_id),
      field: &PROMPT,
      row_id: &self.task_id,
      owner: &self.thread_id,
    }
  }
}

/// A run as its row stores it, for a chat to show.
struct StoredRun {
  id: Uuid,
  thread: ThreadId,
  bot: Uuid,
  status: String,
  trigger: String,
  failure: Option<String>,
}

impl TryFrom<StoredRun> for RunSummary {
  type Error = Error;

  fn try_from(run: StoredRun) -> Result<Self> {
    Ok(Self {
      id: RunId::from(run.id),
      thread: run.thread,
      bot: BotId::from(run.bot),
      status: run.status.parse().map_err(Error::UnknownRunValue)?,
      trigger: run.trigger.parse().map_err(Error::UnknownRunValue)?,
      failure: run
        .failure
        .as_deref()
        .map(str::parse::<RunFailure>)
        .transpose()
        .map_err(Error::UnknownRunValue)?,
    })
  }
}

/// How a settled run, its attempt and its task are stored.
struct Settlement<'a> {
  /// The run's status, as its transition reached it.
  status: RunStatus,
  /// Why it failed, when it failed.
  failure: Option<RunFailure>,
  /// The task's status, when the run ends it.
  task: Option<&'a str>,
  /// When the run is due again, when it is queued again.
  wake_at: Option<Timestamp>,
  /// The attempt's status.
  attempt: &'a str,
}

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// Settles a run that ran under `lease` as `settlement` says. `false` when the lease is lost.
  async fn settle<S>(&self, run: &Run<S>, lease: &Lease, settlement: Settlement<'_>) -> Result<bool> {
    let owner = *lease.owner.as_ref();
    let settled = SettleRun::builder()
      .status(settlement.status.as_ref())
      .error(settlement.failure.map(RunFailure::summary))
      .error_kind(settlement.failure.as_ref().map(AsRef::as_ref))
      .task_status(settlement.task)
      .wake_at(settlement.wake_at.as_ref())
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .attempt_status(settlement.attempt)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(settled.is_some())
  }
}

impl<C: GenericClient + Send + Sync> RunStore for PostgresStore<C> {
  async fn busy(&self, thread: &ThreadId, bot: &BotId, statuses: &[RunStatus]) -> Result<bool> {
    let statuses = Texts::from(statuses);
    let row = GetBusyRun::builder()
      .thread_id(*thread.as_ref())
      .bot_id(*bot.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn queue(&self, run: &NewRun<'_>) -> Result<bool> {
    let thread = LockThread::builder()
      .thread_id(*run.run.thread().as_ref())
      .build()
      .query_opt(&self.client)
      .await?
      .ok_or(Error::NotFound)?;
    let task_id = Uuid::now_v7();
    let prompt = match run.prompt {
      Some(prompt) => Some(
        self
          .cipher
          .seal(
            &TaskRow::new(thread.space_id, task_id, thread.id).prompt(),
            &SealedText::new(prompt.to_owned()),
          )
          .await?,
      ),
      None => None,
    };
    InsertTask::builder()
      .id(task_id)
      .organization_id(thread.organization_id)
      .space_id(thread.space_id)
      .thread_id(thread.id)
      .bot_id(*run.run.bot().as_ref())
      .user_id(*run.person.as_ref())
      .prompt(prompt.as_deref())
      .build()
      .query_one(&self.client)
      .await?;
    let inserted = InsertRun::builder()
      .id(*run.run.id().as_ref())
      .organization_id(thread.organization_id)
      .space_id(thread.space_id)
      .thread_id(thread.id)
      .bot_id(*run.run.bot().as_ref())
      .task_id(task_id)
      .user_id(*run.person.as_ref())
      .trigger(run.trigger.as_ref())
      .source_message_id(run.source.map(|id| *id.as_ref()))
      .reply_optional(run.may_stay_silent)
      .retry_of_run_id(run.retry_of.map(|id| *id.as_ref()))
      .routine_id(run.fired.map(|fired| *fired.routine().as_ref()))
      .slot_at(run.fired.and_then(|fired| fired.slot()).as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(inserted.is_some())
  }

  async fn claim(
    &self,
    worker: WorkerId,
    lease: Duration,
    waiting: &[RunStatus],
    expired: &[RunStatus],
    first: &[RunTrigger],
  ) -> Result<Option<Claimed>> {
    let owner = *worker.as_ref();
    let (waiting, expired, first) = (Texts::from(waiting), Texts::from(expired), Texts::from(first));
    let Some(row) = ClaimRun::builder()
      .owner(Some(owner))
      .lease_seconds(lease.as_secs_f64())
      .waiting(&waiting.0)
      .claimed(&expired.0)
      .person_triggers(&first.0)
      .build()
      .query_opt(&self.client)
      .await?
    else {
      return Ok(None);
    };
    let lease = Lease {
      owner: worker,
      fence: Fence::from(row.lease_fence),
    };
    Ok(Some(Claimed {
      run: Run::<Running>::restore(RunId::from(row.id), row.thread_id.into(), row.bot_id.into(), lease),
      space: row.space_id.into(),
      person: row.user_id.into(),
      trigger: row.trigger.parse().map_err(Error::UnknownRunValue)?,
      source: row.source_message_id.map(MessageId::from),
      may_stay_silent: row.reply_optional,
      routine: row.routine_id.map(RoutineId::from),
    }))
  }

  async fn record_attempt(&self, run: &Run<Running>) -> Result<()> {
    InsertAttempt::builder()
      .run_id(*run.id().as_ref())
      .fence(i64::from(run.fence()))
      .owner(*run.lease().owner.as_ref())
      .build()
      .query_one(&self.client)
      .await?;
    Ok(())
  }

  async fn start(&self, run: &Run<Running>) -> Result<bool> {
    let owner = *run.lease().owner.as_ref();
    let started = StartRun::builder()
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(started.is_some())
  }

  async fn renew(&self, run: &Run<Running>, lease: Duration) -> Result<bool> {
    let owner = *run.lease().owner.as_ref();
    let renewed = RenewLease::builder()
      .lease_seconds(lease.as_secs_f64())
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(renewed.is_some())
  }

  async fn record_model(&self, run: &Run<Running>, provider: &str, model: &str, thinking: Option<ThinkingLevel>) -> Result<bool> {
    let thinking = thinking
      .map(|level| serde_json::to_value(level).map(|value| value.as_str().map(str::to_owned)))
      .transpose()?
      .flatten();
    let owner = *run.lease().owner.as_ref();
    let recorded = RecordRunModel::builder()
      .provider(Some(provider))
      .model_id(Some(model))
      .thinking_level(thinking.as_deref())
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(recorded.is_some())
  }

  async fn retried(&self, run: RunId) -> Result<u64> {
    let row = CountRetriedAttempts::builder()
      .run_id(*run.as_ref())
      .build()
      .query_one(&self.client)
      .await?;
    Ok(u64::try_from(row.retried)?)
  }

  async fn prompt(&self, run: &Claimed) -> Result<Option<String>> {
    let row = GetTaskPrompt::builder()
      .run_id(*run.run.id().as_ref())
      .build()
      .query_opt(&self.client)
      .await?
      .ok_or(Error::NotFound)?;
    let Some(sealed) = row.prompt else {
      return Ok(None);
    };
    let location = TaskRow::new(*run.space.as_ref(), row.id, *run.run.thread().as_ref());
    let opened: SealedText = self.cipher.open(&location.prompt(), sealed).await?;
    Ok(Some(opened.0))
  }

  async fn complete(&self, run: &Run<Completed>, lease: &Lease) -> Result<bool> {
    let settlement = Settlement {
      status: run.status(),
      failure: None,
      task: Some("completed"),
      wake_at: None,
      attempt: "completed",
    };
    self.settle(run, lease, settlement).await
  }

  async fn ask(&self, run: &Run<WaitingInput>, lease: &Lease) -> Result<bool> {
    let settlement = Settlement {
      status: run.status(),
      failure: None,
      task: None,
      wake_at: None,
      attempt: "waiting_input",
    };
    self.settle(run, lease, settlement).await
  }

  async fn fail(&self, run: &Run<Failed>, lease: &Lease) -> Result<bool> {
    let settlement = Settlement {
      status: run.status(),
      failure: Some(run.failure()),
      task: Some("failed"),
      wake_at: None,
      attempt: "failed",
    };
    self.settle(run, lease, settlement).await
  }

  async fn retry(&self, run: &Run<Queued>, lease: &Lease, failure: RunFailure, wake_at: Timestamp) -> Result<bool> {
    let settlement = Settlement {
      status: run.status(),
      failure: Some(failure),
      task: None,
      wake_at: Some(wake_at),
      attempt: "retried",
    };
    self.settle(run, lease, settlement).await
  }

  async fn cancel(&self, run: &Run<Cancelled>, lease: &Lease) -> Result<bool> {
    let owner = *lease.owner.as_ref();
    let cancelled = CancelRun::builder()
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(cancelled.is_some())
  }

  async fn cancel_thread(&self, thread: &ThreadId, statuses: &[RunStatus]) -> Result<Vec<BotRun>> {
    let statuses = Texts::from(statuses);
    let cancelled = CancelThreadRuns::builder()
      .thread_id(*thread.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_many(&self.client)
      .await?;
    cancelled
      .into_iter()
      .map(|run| {
        Ok(BotRun {
          id: RunId::from(run.id),
          bot: run.bot_id.into(),
        })
      })
      .collect()
  }

  async fn resume_answered(&self, thread: &ThreadId, ask: MessageId, person: &PersonId) -> Result<Option<BotRun>> {
    let row = ResumeAnsweredRun::builder()
      .message_id(*ask.as_ref())
      .thread_id(*thread.as_ref())
      .user_id(*person.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        Ok(BotRun {
          id: RunId::from(row.id),
          bot: row.bot_id.into(),
        })
      })
      .transpose()
  }

  async fn message_run(&self, thread: &ThreadId, message: MessageId) -> Result<Option<MessageRun>> {
    let row = GetMessageRun::builder()
      .message_id(*message.as_ref())
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        Ok(MessageRun {
          person: row.user_id.into(),
          status: row.status.parse().map_err(Error::UnknownRunValue)?,
        })
      })
      .transpose()
  }

  async fn waiting_ask(&self, thread: &ThreadId, person: &PersonId) -> Result<Option<WaitingAsk>> {
    let row = GetWaitingAsk::builder()
      .thread_id(*thread.as_ref())
      .user_id(*person.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        Ok(WaitingAsk {
          bot: row.bot_id.into(),
          ask: MessageId::from(row.message_id),
        })
      })
      .transpose()
  }

  async fn recent_reaction(&self, thread: &ThreadId, bot: &BotId, cooldown: Duration) -> Result<bool> {
    let row = GetRecentReactionRun::builder()
      .thread_id(*thread.as_ref())
      .bot_id(*bot.as_ref())
      .cooldown_seconds(cooldown.as_secs_f64())
      .build()
      .query_one(&self.client)
      .await?;
    Ok(row.recent)
  }

  async fn runs(&self, thread: &ThreadId, statuses: &[RunStatus]) -> Result<Vec<RunSummary>> {
    let statuses = Texts::from(statuses);
    let rows = ListThreadRuns::builder()
      .thread_id(*thread.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_many(&self.client)
      .await?;
    rows
      .into_iter()
      .map(|row| {
        RunSummary::try_from(StoredRun {
          id: row.id,
          thread: *thread,
          bot: row.bot_id,
          status: row.status,
          trigger: row.trigger,
          failure: row.error_kind,
        })
      })
      .collect()
  }

  async fn newest_run(&self, thread: &ThreadId) -> Result<Option<RunSummary>> {
    let row = GetNewestRun::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        RunSummary::try_from(StoredRun {
          id: row.id,
          thread: *thread,
          bot: row.bot_id,
          status: row.status,
          trigger: row.trigger,
          failure: row.error_kind,
        })
      })
      .transpose()
  }

  async fn retryable(&self, thread: &ThreadId, run: RunId) -> Result<Option<RetryableRun>> {
    let row = GetRun::builder()
      .id(*run.as_ref())
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        Ok(RetryableRun {
          bot: row.bot_id.into(),
          status: row.status.parse().map_err(Error::UnknownRunValue)?,
          trigger: row.trigger.parse().map_err(Error::UnknownRunValue)?,
          person: row.user_id.into(),
          answered: row.answered,
        })
      })
      .transpose()
  }

  async fn space_runs(&self, space: &SpaceId, statuses: &[RunStatus]) -> Result<Vec<RunSummary>> {
    let statuses = Texts::from(statuses);
    let rows = ListSpaceRuns::builder()
      .space_id(*space.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_many(&self.client)
      .await?;
    rows
      .into_iter()
      .map(|row| {
        RunSummary::try_from(StoredRun {
          id: row.id,
          thread: row.thread_id.into(),
          bot: row.bot_id,
          status: row.status,
          trigger: row.trigger,
          failure: row.error_kind,
        })
      })
      .collect()
  }
}
