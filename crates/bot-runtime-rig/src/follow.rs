use std::{collections::VecDeque, future::pending, time::Duration};

use bot_runtime::{
  Access, Error, EventStore, Host, Logged, MessageStore, PersonId, Result, RunId, RunStore, SpaceId, ThreadEvent, ThreadId, ThreadStore,
};
use futures_util::{StreamExt, TryStreamExt};
use jiff::Timestamp;
use protocol::{ChatEvent, ChatEventKind, RunActivity, RunState, RunUpdate, RunsFilter, RunsQuery, SpaceChange, ThreadMessage};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{
  rules,
  runtime::RigRuntime,
  wire::{Hosted, Listed, ReadBy, Shown},
};

const RECENT_CHATS: u32 = 20;

const EVENT_BATCH: u32 = 200;

const CATCH_UP: Duration = Duration::from_secs(30);

pub(crate) struct Following<H: Host> {
  runtime: RigRuntime<H>,
  caller: H::Caller,
  person: PersonId,
  thread: ThreadId,
  cursor: i64,
  ready: VecDeque<ChatEvent>,
  signals: Receiver<ThreadId>,
}

pub(crate) struct Watching<H: Host> {
  runtime: RigRuntime<H>,
  space: SpaceId,
  seen: Seen,
  signals: Receiver<ThreadId>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Seen {
  active: Vec<(RunId, RunState)>,
  settled: Option<Timestamp>,
}

impl<H: Host> Following<H> {
  pub(crate) fn new(runtime: RigRuntime<H>, caller: H::Caller, person: PersonId, thread: ThreadId, cursor: i64) -> Self {
    Self {
      signals: runtime.signals.subscribe(),
      runtime,
      caller,
      person,
      thread,
      cursor,
      ready: VecDeque::new(),
    }
  }

  pub(crate) async fn next(&mut self) -> Result<Option<ChatEvent>> {
    loop {
      if let Some(event) = self.ready.pop_front() {
        return Ok(Some(event));
      }
      match self.read().await {
        Err(Error::NotFound) => return Ok(None),
        Err(error) => return Err(error),
        Ok(true) => {}
        Ok(false) => self.wait().await,
      }
    }
  }

  async fn read(&mut self) -> Result<bool> {
    let session = self.runtime.host.session().await.hosted()?;
    session.reach(&self.caller, &self.thread).await.hosted()?.ok_or(Error::NotFound)?;
    let events: Vec<Logged> = session
      .events_after(&self.thread, self.cursor, EVENT_BATCH)
      .try_collect()
      .await
      .hosted()?;
    let found = !events.is_empty();
    for Logged { cursor, event } in events {
      self.cursor = cursor;
      let kind = match event {
        ThreadEvent::Message { message } => {
          let Some(entry) = session
            .message(message)
            .await
            .hosted()?
            .filter(|entry| entry.message.thread_id == self.thread)
          else {
            continue;
          };
          let message = ThreadMessage::try_from(ReadBy {
            entry,
            person: &self.person,
          })?;
          ChatEventKind::Message {
            message: Box::new(message),
          }
        }
        ThreadEvent::Run {
          run,
          bot,
          status,
          trigger,
          failure,
        } => ChatEventKind::Run {
          run: RunUpdate::from(Shown {
            id: run,
            bot,
            status,
            trigger,
            failure,
          }),
        },
        ThreadEvent::Progress { run, bot, text } => ChatEventKind::Progress {
          delta: text,
          run_id: run.to_string(),
          bot_id: bot.to_string(),
        },
        ThreadEvent::Thinking { run, bot } => ChatEventKind::Thinking {
          run_id: run.to_string(),
          bot_id: bot.to_string(),
        },
        ThreadEvent::Cleared => ChatEventKind::Cleared,
      };
      self.ready.push_back(ChatEvent { cursor, kind });
    }
    Ok(found)
  }

  async fn wait(&mut self) {
    let (signals, thread) = (&mut self.signals, &self.thread);
    let signalled = async {
      loop {
        match signals.recv().await {
          Ok(signalled) if signalled == *thread => return,
          Ok(_) => {}
          Err(RecvError::Lagged(_)) => return,
          Err(RecvError::Closed) => pending::<()>().await,
        }
      }
    };
    tokio::select! {
      () = signalled => {}
      () = tokio::time::sleep(CATCH_UP) => {}
    }
  }
}

impl<H: Host> Watching<H> {
  pub(crate) async fn new(runtime: RigRuntime<H>, space: SpaceId) -> Result<Self> {
    let signals = runtime.signals.subscribe();
    let seen = runtime.seen(&space).await?;
    Ok(Self {
      runtime,
      space,
      seen,
      signals,
    })
  }

  pub(crate) async fn next(&mut self) -> Result<SpaceChange> {
    loop {
      self.wait().await?;
      let now = self.runtime.seen(&self.space).await?;
      if now != self.seen {
        self.seen = now;
        return Ok(SpaceChange::Runs);
      }
    }
  }

  async fn wait(&mut self) -> Result<()> {
    loop {
      let changed = tokio::select! {
        signal = self.signals.recv() => match signal {
          Ok(thread) => Some(thread),
          Err(RecvError::Lagged(_)) => None,
          Err(RecvError::Closed) => {
            tokio::time::sleep(CATCH_UP).await;
            None
          }
        },
        () = tokio::time::sleep(CATCH_UP) => None,
      };
      let Some(thread) = changed else {
        return Ok(());
      };
      let session = self.runtime.host.session().await.hosted()?;
      if session.thread_space(&thread).await.hosted()?.as_ref() == Some(&self.space) {
        return Ok(());
      }
    }
  }
}

impl<H: Host> RigRuntime<H> {
  pub(crate) async fn member(&self, caller: &H::Caller, space: &SpaceId) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    session.reach_space(caller, space).await.hosted()?.ok_or(Error::NotFound)?;
    Ok(())
  }

  pub(crate) async fn space_activity(&self, space: &SpaceId, query: &RunsQuery) -> Result<Vec<RunActivity>> {
    let listed: fn(RunState) -> bool = match query.filter {
      RunsFilter::Active => rules::is_active,
      RunsFilter::Recent => |status| !rules::is_active(status),
    };
    let statuses = match query.status {
      Some(status) if listed(status) => vec![status],
      Some(_) => return Ok(Vec::new()),
      None => Self::statuses(listed),
    };
    let session = self.host.session().await.hosted()?;
    let runs = match query.filter {
      RunsFilter::Active => session.active_runs(space, &statuses).await,
      RunsFilter::Recent => session.recent_runs(space, &statuses, RECENT_CHATS).await,
    }
    .hosted()?;
    Ok(runs.into_iter().map(|run| RunActivity::from(Listed(run))).collect())
  }

  pub(crate) async fn seen(&self, space: &SpaceId) -> Result<Seen> {
    let session = self.host.session().await.hosted()?;
    let runs = session.space_runs(space, &Self::statuses(rules::is_active)).await.hosted()?;
    let settled = session
      .last_settled(space, &Self::statuses(|status| !rules::is_active(status)))
      .await
      .hosted()?;
    Ok(Seen {
      active: runs.into_iter().map(|run| (run.id, run.status)).collect(),
      settled,
    })
  }

  pub(crate) async fn relay(&self) {
    let mut signals = Box::pin(self.host.signals());
    while let Some(thread) = signals.next().await {
      self.wake.notify_waiters();
      self.signals.send(thread).unwrap_or_default();
    }
  }
}
