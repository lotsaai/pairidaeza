use bot_runtime::{BotId, EventKind, EventStore, Logged, MessageId, RunFailure, RunId, ThreadEvent, ThreadId};
use deadpool_postgres::GenericClient;
use futures_util::{Stream, TryStreamExt, stream};
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, Keyring, Location};
use pairidaezad_storage::{AppendEvent, DeleteRunEvents, GetEventCursor, GetThreadSpace, ListEventsAfter};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{PostgresStore, SealedText, Texts};
use crate::{Error, Result};

/// A reply's progress, sealed under its space's keyring in the event that carries it.
static DELTA: FieldSpec = FieldSpec::new(EntityKind::from_static("thread_events"), FieldName::from_static("delta"));

/// Where a run's progress is stored, which is what it is sealed to: the run `run_id` of `thread_id` in `space_id`, each as its text.
struct RunRow {
  space_id: String,
  run_id: String,
  thread_id: String,
}

impl RunRow {
  /// The row of the run `run_id` of `thread_id`, sealed under the keyring of `space_id`.
  fn new(space_id: Uuid, run_id: Uuid, thread_id: Uuid) -> Self {
    Self {
      space_id: space_id.to_string(),
      run_id: run_id.to_string(),
      thread_id: thread_id.to_string(),
    }
  }

  /// Where the run's reply progress is stored.
  fn delta(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Space(&self.space_id),
      field: &DELTA,
      row_id: &self.run_id,
      owner: &self.thread_id,
    }
  }
}

/// An event of a thread's log as stored: it names what changed; the one that carries words carries them sealed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum StoredEvent {
  /// A message was written or changed.
  Message {
    #[serde(rename = "messageId")]
    message_id: Uuid,
  },
  /// A run changed status.
  Run {
    #[serde(rename = "runId")]
    run_id: Uuid,
    #[serde(rename = "botId")]
    bot_id: Uuid,
    status: String,
    trigger: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
  },
  /// A run's reply grew by the sealed `delta`.
  Progress {
    #[serde(rename = "runId")]
    run_id: Uuid,
    #[serde(rename = "botId")]
    bot_id: Uuid,
    delta: Vec<u8>,
  },
  /// A run's bot is thinking.
  Thinking {
    #[serde(rename = "runId")]
    run_id: Uuid,
    #[serde(rename = "botId")]
    bot_id: Uuid,
  },
  /// The thread was cleared.
  Cleared,
}

/// An event kind as the log stores it.
struct Kind(EventKind);

impl AsRef<str> for Kind {
  fn as_ref(&self) -> &str {
    match self.0 {
      EventKind::Message => "message",
      EventKind::Run => "run",
      EventKind::Progress => "progress",
      EventKind::Thinking => "thinking",
      EventKind::Cleared => "cleared",
    }
  }
}

impl From<&ThreadEvent> for Kind {
  fn from(event: &ThreadEvent) -> Self {
    Self(match event {
      ThreadEvent::Message { .. } => EventKind::Message,
      ThreadEvent::Run { .. } => EventKind::Run,
      ThreadEvent::Progress { .. } => EventKind::Progress,
      ThreadEvent::Thinking { .. } => EventKind::Thinking,
      ThreadEvent::Cleared => EventKind::Cleared,
    })
  }
}

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// The space of `thread`, whose keyring seals the words its events carry.
  async fn event_space(&self, thread: &ThreadId) -> Result<Option<Uuid>> {
    let row = GetThreadSpace::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| row.space_id))
  }

  /// `event` as the log of `thread` stores it, its words sealed. `None` when the thread does not exist.
  async fn stored(&self, thread: &ThreadId, event: &ThreadEvent) -> Result<Option<StoredEvent>> {
    Ok(Some(match event {
      ThreadEvent::Message { message } => StoredEvent::Message {
        message_id: *message.as_ref(),
      },
      ThreadEvent::Run {
        run,
        bot,
        status,
        trigger,
        failure,
      } => StoredEvent::Run {
        run_id: *run.as_ref(),
        bot_id: *bot.as_ref(),
        status: status.as_ref().to_owned(),
        trigger: trigger.as_ref().to_owned(),
        failure: failure.map(|failure| failure.as_ref().to_owned()),
      },
      ThreadEvent::Progress { run, bot, text } => {
        let Some(space) = self.event_space(thread).await? else {
          return Ok(None);
        };
        let row = RunRow::new(space, *run.as_ref(), *thread.as_ref());
        let delta = self.cipher.seal(&row.delta(), &SealedText::new(text.clone())).await?;
        StoredEvent::Progress {
          run_id: *run.as_ref(),
          bot_id: *bot.as_ref(),
          delta,
        }
      }
      ThreadEvent::Thinking { run, bot } => StoredEvent::Thinking {
        run_id: *run.as_ref(),
        bot_id: *bot.as_ref(),
      },
      ThreadEvent::Cleared => StoredEvent::Cleared,
    }))
  }

  /// A stored event of `thread`, its words opened; `space` holds the thread's space once a progress event read it.
  async fn opened(&self, thread: &ThreadId, space: &mut Option<Uuid>, stored: StoredEvent) -> Result<ThreadEvent> {
    Ok(match stored {
      StoredEvent::Message { message_id } => ThreadEvent::Message {
        message: MessageId::from(message_id),
      },
      StoredEvent::Run {
        run_id,
        bot_id,
        status,
        trigger,
        failure,
      } => ThreadEvent::Run {
        run: RunId::from(run_id),
        bot: BotId::from(bot_id),
        status: status.parse().map_err(Error::UnknownRunValue)?,
        trigger: trigger.parse().map_err(Error::UnknownRunValue)?,
        failure: failure
          .as_deref()
          .map(str::parse::<RunFailure>)
          .transpose()
          .map_err(Error::UnknownRunValue)?,
      },
      StoredEvent::Progress { run_id, bot_id, delta } => {
        if space.is_none() {
          *space = self.event_space(thread).await?;
        }
        let space_id = space.ok_or(Error::NotFound)?;
        let row = RunRow::new(space_id, run_id, *thread.as_ref());
        let opened: SealedText = self.cipher.open(&row.delta(), delta).await?;
        ThreadEvent::Progress {
          run: RunId::from(run_id),
          bot: BotId::from(bot_id),
          text: opened.0,
        }
      }
      StoredEvent::Thinking { run_id, bot_id } => ThreadEvent::Thinking {
        run: RunId::from(run_id),
        bot: BotId::from(bot_id),
      },
      StoredEvent::Cleared => ThreadEvent::Cleared,
    })
  }
}

impl<C: GenericClient + Send + Sync> EventStore for PostgresStore<C> {
  async fn append(&self, thread: &ThreadId, run: Option<RunId>, event: &ThreadEvent) -> Result<Option<i64>> {
    let Some(stored) = self.stored(thread, event).await? else {
      return Ok(None);
    };
    let payload = serde_json::to_value(&stored)?;
    let row = AppendEvent::builder()
      .thread_id(*thread.as_ref())
      .run_id(run.map(|run| *run.as_ref()))
      .event_type(Kind::from(event).as_ref())
      .payload(&payload)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| row.seq))
  }

  async fn delete_run_events(&self, run: RunId, kinds: &[EventKind]) -> Result<()> {
    let kinds: Vec<Kind> = kinds.iter().copied().map(Kind).collect();
    let types = Texts::from(kinds.as_slice());
    DeleteRunEvents::builder()
      .run_id(*run.as_ref())
      .event_types(&types.0)
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  fn events_after(&self, thread: &ThreadId, after: i64, limit: u32) -> impl Stream<Item = Result<Logged>> + Send {
    stream::once(async move {
      let rows = ListEventsAfter::builder()
        .thread_id(*thread.as_ref())
        .after(after)
        .page_limit(i64::from(limit))
        .build()
        .query_many(&self.client)
        .await?;
      let mut space = None;
      let mut logged = Vec::with_capacity(rows.len());
      for row in rows {
        let stored: StoredEvent = serde_json::from_value(row.payload)?;
        logged.push(Ok(Logged {
          cursor: row.seq,
          event: self.opened(thread, &mut space, stored).await?,
        }));
      }
      Ok::<_, Error>(stream::iter(logged))
    })
    .try_flatten()
  }

  async fn cursor(&self, thread: &ThreadId) -> Result<Option<i64>> {
    let row = GetEventCursor::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| row.seq))
  }
}
