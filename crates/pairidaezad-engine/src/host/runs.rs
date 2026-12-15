use std::time::Duration;

use bot_runtime::{
  ActivityRun, BotId, BotRun, Cancelled, Claimed, Completed, ConnectionId, Failed, Fence, HeldModel, Lease, MessageId, MessageRun,
  ModelPin, ModelUsage, NewRun, PersonId, Queued, RetryableRun, RoutineId, Run, RunFailure, RunId, RunStore, RunSummary, Running, SpaceId,
  ThreadId, WaitingAsk, WaitingInput, WorkerId,
};
use deadpool_postgres::GenericClient;
use jiff::Timestamp;
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  CancelRun, CancelThreadRuns, ClaimRun, CountRetriedAttempts, GetBusyRun, GetMessageRun, GetNewestRun, GetRecentReactionRun, GetRun,
  GetSpaceLastSettled, GetTaskPrompt, GetWaitingAsk, InsertAttempt, InsertRun, InsertRunUsage, InsertTask, ListActiveSpaceRuns,
  ListActiveSpaceRunsRow, ListRecentSpaceRuns, ListRecentSpaceRunsRow, ListSpaceRuns, ListThreadRuns, LockThread, RecordRunModel,
  RenewLease, ResumeAnsweredRun, SettleRun, StartRun,
};
use protocol::{MessageBlock, RunState, RunTrigger, ThinkingLevel};
use uuid::Uuid;

use super::{PostgresStore, Texts, spelling};
use crate::{
  Error, Result,
  credentials::{thinking_level, thinking_text},
};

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
      status: spelling::parse_status(&run.status)?,
      trigger: spelling::parse_trigger(&run.trigger)?,
      failure: run
        .failure
        .as_deref()
        .map(str::parse::<RunFailure>)
        .transpose()
        .map_err(Error::UnknownRunValue)?,
    })
  }
}

/// A run as Activity's queries read it, whichever query read it.
struct ListedRun {
  id: Uuid,
  space_id: Uuid,
  thread_id: Uuid,
  bot_id: Uuid,
  bot_name: String,
  group_name: Option<String>,
  status: String,
  trigger: String,
  changed_at: Timestamp,
  task_id: Uuid,
  prompt: Option<Vec<u8>>,
  message_id: Option<Uuid>,
  message_blocks: Option<Vec<u8>>,
}

macro_rules! listed_from {
  ($row:ty) => {
    impl From<$row> for ListedRun {
      fn from(row: $row) -> Self {
        Self {
          id: row.id,
          space_id: row.space_id,
          thread_id: row.thread_id,
          bot_id: row.bot_id,
          bot_name: row.bot_name,
          group_name: row.group_name,
          status: row.status,
          trigger: row.trigger,
          changed_at: row.changed_at,
          task_id: row.task_id,
          prompt: row.prompt,
          message_id: row.message_id,
          message_blocks: row.message_blocks,
        }
      }
    }
  };
}

listed_from!(ListActiveSpaceRunsRow);
listed_from!(ListRecentSpaceRunsRow);

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// A run Activity's queries read, with what it was asked opened: the routine's instruction its task holds, else the first words of
  /// the message it answers.
  async fn activity_run(&self, run: ListedRun) -> Result<ActivityRun> {
    let prompt = match (run.prompt, run.message_id.zip(run.message_blocks)) {
      (Some(sealed), _) => {
        let location = TaskRow::new(run.space_id, run.task_id, run.thread_id);
        let opened: SealedText = self.cipher.open(&location.prompt(), sealed).await?;
        opened.0
      }
      (None, Some((id, sealed))) => {
        let blocks = self.open_blocks(run.space_id, id, run.thread_id, sealed).await?;
        blocks.iter().find_map(MessageBlock::spoken).unwrap_or_default().to_owned()
      }
      (None, None) => String::new(),
    };
    Ok(ActivityRun {
      id: RunId::from(run.id),
      thread: ThreadId::from(run.thread_id),
      bot: BotId::from(run.bot_id),
      bot_name: run.bot_name,
      group_name: run.group_name,
      status: spelling::parse_status(&run.status)?,
      trigger: spelling::parse_trigger(&run.trigger)?,
      prompt,
      changed_at: run.changed_at,
    })
  }
}

/// How a settled run, its attempt and its task are stored.
struct Settlement<'a> {
  /// The run's status, as its transition reached it.
  status: RunState,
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
      .status(spelling::status_text(settlement.status))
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
  async fn busy(&self, thread: &ThreadId, bot: &BotId, statuses: &[RunState]) -> Result<bool> {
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
    let thinking = run.pin.map(|pin| thinking_text(pin.thinking)).transpose()?.flatten();
    let inserted = InsertRun::builder()
      .id(*run.run.id().as_ref())
      .organization_id(thread.organization_id)
      .space_id(thread.space_id)
      .thread_id(thread.id)
      .bot_id(*run.run.bot().as_ref())
      .task_id(task_id)
      .user_id(*run.person.as_ref())
      .trigger(spelling::trigger_text(run.trigger))
      .source_message_id(run.source.map(|id| *id.as_ref()))
      .reply_optional(run.may_stay_silent)
      .retry_of_run_id(run.retry_of.map(|id| *id.as_ref()))
      .routine_id(run.fired.map(|fired| *fired.routine().as_ref()))
      .slot_at(run.fired.and_then(|fired| fired.slot()).as_ref())
      .model_provider(run.pin.map(|pin| pin.provider.as_str()))
      .model_id(run.pin.map(|pin| pin.model.as_str()))
      .thinking_level(thinking.as_deref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(inserted.is_some())
  }

  async fn claim(
    &self,
    worker: WorkerId,
    lease: Duration,
    waiting: &[RunState],
    expired: &[RunState],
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
    let pin = match (row.model_provider, row.model_id) {
      (Some(provider), Some(model)) => Some(ModelPin {
        provider,
        model,
        thinking: thinking_level(row.thinking_level)?,
      }),
      _ => None,
    };
    // A pin holds the run to its model; a turn that paused on a question after moving to a backup resumes on that backup; any other run's model columns only record what its last attempt called.
    let model = match pin {
      Some(pin) if row.model_pinned => Some(HeldModel::Pinned(pin)),
      Some(pin) if row.turn_saved && row.model_backup => Some(HeldModel::Resumed {
        pin,
        connection: row.model_connection_id.map(ConnectionId::from),
      }),
      _ => None,
    };
    Ok(Some(Claimed {
      run: Run::<Running>::restore(RunId::from(row.id), row.thread_id.into(), row.bot_id.into(), lease),
      space: row.space_id.into(),
      person: row.user_id.into(),
      trigger: spelling::parse_trigger(&row.trigger)?,
      source: row.source_message_id.map(MessageId::from),
      may_stay_silent: row.reply_optional,
      routine: row.routine_id.map(RoutineId::from),
      model,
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

  async fn record_model(
    &self,
    run: &Run<Running>,
    provider: &str,
    model: &str,
    thinking: Option<ThinkingLevel>,
    connection: Option<ConnectionId>,
    backup: bool,
  ) -> Result<bool> {
    let thinking = thinking_text(thinking)?;
    let owner = *run.lease().owner.as_ref();
    let recorded = RecordRunModel::builder()
      .provider(Some(provider))
      .model_id(Some(model))
      .thinking_level(thinking.as_deref())
      .connection_id(connection.map(|connection| *connection.as_ref()))
      .backup(backup)
      .id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(recorded.is_some())
  }

  async fn record_usage(&self, run: &Run<Running>, usage: &ModelUsage) -> Result<bool> {
    let count = |tokens: Option<u64>| tokens.map(i64::try_from).transpose();
    let owner = *run.lease().owner.as_ref();
    let recorded = InsertRunUsage::builder()
      .input_tokens(count(usage.input_tokens)?)
      .output_tokens(count(usage.output_tokens)?)
      .total_tokens(count(usage.total_tokens)?)
      .cached_tokens(count(usage.cached_tokens)?)
      .cost_usd(usage.cost_usd)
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

  async fn cancel_thread(&self, thread: &ThreadId, statuses: &[RunState]) -> Result<Vec<BotRun>> {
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
          status: spelling::parse_status(&row.status)?,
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

  async fn runs(&self, thread: &ThreadId, statuses: &[RunState]) -> Result<Vec<RunSummary>> {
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
        let pin = match (row.model_pinned, row.model_provider, row.model_id) {
          (true, Some(provider), Some(model)) => Some(ModelPin {
            provider,
            model,
            thinking: thinking_level(row.thinking_level)?,
          }),
          _ => None,
        };
        Ok(RetryableRun {
          bot: row.bot_id.into(),
          status: spelling::parse_status(&row.status)?,
          trigger: spelling::parse_trigger(&row.trigger)?,
          person: row.user_id.into(),
          answered: row.answered,
          pin,
        })
      })
      .transpose()
  }

  async fn space_runs(&self, space: &SpaceId, statuses: &[RunState]) -> Result<Vec<RunSummary>> {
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

  async fn last_settled(&self, space: &SpaceId, statuses: &[RunState]) -> Result<Option<Timestamp>> {
    let statuses = Texts::from(statuses);
    let row = GetSpaceLastSettled::builder()
      .space_id(*space.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.and_then(|row| row.completed_at))
  }

  async fn active_runs(&self, space: &SpaceId, statuses: &[RunState]) -> Result<Vec<ActivityRun>> {
    let statuses = Texts::from(statuses);
    let rows = ListActiveSpaceRuns::builder()
      .space_id(*space.as_ref())
      .statuses(&statuses.0)
      .build()
      .query_many(&self.client)
      .await?;
    let mut runs = Vec::with_capacity(rows.len());
    for row in rows {
      runs.push(self.activity_run(row.into()).await?);
    }
    Ok(runs)
  }

  async fn recent_runs(&self, space: &SpaceId, statuses: &[RunState], limit: u32) -> Result<Vec<ActivityRun>> {
    let statuses = Texts::from(statuses);
    let rows = ListRecentSpaceRuns::builder()
      .space_id(*space.as_ref())
      .statuses(&statuses.0)
      .chat_limit(i64::from(limit))
      .build()
      .query_many(&self.client)
      .await?;
    let mut runs = Vec::with_capacity(rows.len());
    for row in rows {
      runs.push(self.activity_run(row.into()).await?);
    }
    Ok(runs)
  }
}
