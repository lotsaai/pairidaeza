//! Followers: a chat's events, read again whenever the host signals that a thread's log gained an event, and a space's runs, signalled
//! whenever one changes status.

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

/// How many chats Activity lists settled runs of.
const RECENT_CHATS: u32 = 20;

/// How many events a follower reads at once.
const EVENT_BATCH: u32 = 200;

/// How long a follower waits for a signal before it reads its chat's log again, in case a signal was lost.
const CATCH_UP: Duration = Duration::from_secs(30);

/// What a follower of a chat holds between events.
pub(crate) struct Following<H: Host> {
  /// The runtime whose host is read.
  pub(crate) runtime: RigRuntime<H>,
  /// Who follows.
  pub(crate) caller: H::Caller,
  /// The person the follower is in the thread's space.
  pub(crate) person: PersonId,
  /// The thread followed.
  pub(crate) thread: ThreadId,
  /// The cursor of the last event read.
  pub(crate) cursor: i64,
  /// The events read and not yet given.
  pub(crate) ready: VecDeque<ChatEvent>,
  /// The threads whose logs gained an event.
  pub(crate) signals: Receiver<ThreadId>,
}

/// What a follower of a space's runs holds between changes.
pub(crate) struct Watching<H: Host> {
  /// The runtime whose host is read.
  pub(crate) runtime: RigRuntime<H>,
  /// The space followed.
  pub(crate) space: SpaceId,
  /// The space's runs as last read.
  pub(crate) seen: Seen,
  /// The threads whose logs gained an event.
  pub(crate) signals: Receiver<ThreadId>,
}

/// What a follower of a space's runs compares between reads: the runs that work or wait with their statuses, and when the latest run
/// settled, so a run that started and settled between two reads still counts.
#[derive(PartialEq, Eq)]
pub(crate) struct Seen {
  active: Vec<(RunId, RunState)>,
  settled: Option<Timestamp>,
}

impl<H: Host> Following<H> {
  /// The next event of the chat. `None` once the caller no longer reaches the thread.
  pub(crate) async fn next(&mut self) -> Result<Option<ChatEvent>> {
    loop {
      if let Some(event) = self.ready.pop_front() {
        return Ok(Some(event));
      }
      match self.read().await {
        // The caller left the thread's space, or the thread is gone.
        Err(Error::NotFound) => return Ok(None),
        Err(error) => return Err(error),
        Ok(true) => {}
        Ok(false) => self.wait().await,
      }
    }
  }

  /// Reads the next events of the log into `ready`, after checking the caller still reaches the thread. Answers whether there were
  /// any.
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
          // A message deleted since is no longer the chat's.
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

  /// Waits for a signal that the chat's log gained an event, or for the catch-up interval.
  async fn wait(&mut self) {
    let (signals, thread) = (&mut self.signals, &self.thread);
    let signalled = async {
      loop {
        match signals.recv().await {
          Ok(signalled) if signalled == *thread => return,
          Ok(_) => {}
          // Missed signals may include this chat's; reading the log again covers them.
          Err(RecvError::Lagged(_)) => return,
          // The relay stopped; the catch-up interval still bounds the wait.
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
  /// The next change of the space's runs: one of them started, moved on or settled.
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

  /// Waits for a thread of the space to gain an event; a lost signal or the catch-up interval ends the wait too.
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
  /// Refuses as not found a space the caller is not a member of.
  pub(crate) async fn member(&self, caller: &H::Caller, space: &SpaceId) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    session.reach_space(caller, space).await.hosted()?.ok_or(Error::NotFound)?;
    Ok(())
  }

  /// The runs of `space` its Activity lists, as `query` asks. A status the filter does not list answers none.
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

  /// The space's runs as a follower compares them.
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

  /// Relays the host's signals of committed events to this process's followers and wakes its workers, until the host's signals end.
  /// Followers and workers look again on their own schedule, so a signal lost meanwhile only delays them.
  pub(crate) async fn relay(&self) {
    let mut signals = Box::pin(self.host.signals());
    while let Some(thread) = signals.next().await {
      self.wake.notify_waiters();
      // No follower is a normal state; the signal then reaches no one.
      self.signals.send(thread).unwrap_or_default();
    }
  }
}
