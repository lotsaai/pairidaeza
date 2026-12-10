//! Followers: a chat's events and a space's chat activity, read again whenever the host signals that a thread's log gained an event.

use std::{
  collections::{HashMap, VecDeque},
  future::pending,
  time::Duration,
};

use bot_runtime::{
  Access, Error, EventStore, Host, Logged, MessageStore, PersonId, Result, RunStatus, RunStore, SpaceId, ThreadEvent, ThreadId, ThreadStore,
};
use futures_util::{StreamExt, TryStreamExt};
use protocol::{ChatActivity, ChatEvent, ChatEventKind, RunUpdate, ThreadMessage};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{
  runtime::RigRuntime,
  wire::{Hosted, ReadBy, Shown},
};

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

/// What a follower of a space's chat list holds between changes.
pub(crate) struct Watching<H: Host> {
  /// The runtime whose host is read.
  pub(crate) runtime: RigRuntime<H>,
  /// Who follows.
  pub(crate) caller: H::Caller,
  /// The space followed.
  pub(crate) space: SpaceId,
  /// The activity read and not yet given.
  pub(crate) ready: VecDeque<ChatActivity>,
  /// The threads whose logs gained an event.
  pub(crate) signals: Receiver<ThreadId>,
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
  /// The next change of the space's chat list.
  pub(crate) async fn next(&mut self) -> Result<ChatActivity> {
    loop {
      if let Some(activity) = self.ready.pop_front() {
        return Ok(activity);
      }
      self.wait().await?;
    }
  }

  /// Waits for a chat of the space to gain an event, then queues its activity; a lost signal or the catch-up interval queues every
  /// chat's.
  async fn wait(&mut self) -> Result<()> {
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
    if let Some(thread) = &changed {
      let session = self.runtime.host.session().await.hosted()?;
      if session.thread_space(thread).await.hosted()?.as_ref() != Some(&self.space) {
        return Ok(());
      }
    }
    let activity = self.runtime.space_activity(&self.caller, &self.space).await?;
    let changed = changed.map(|thread| thread.to_string());
    self.ready.extend(
      activity
        .into_iter()
        .filter(|chat| changed.as_ref().is_none_or(|thread| chat.chat_id == *thread)),
    );
    Ok(())
  }
}

impl<H: Host> RigRuntime<H> {
  /// Refuses as not found a space the caller is not a member of.
  pub(crate) async fn member(&self, caller: &H::Caller, space: &SpaceId) -> Result<()> {
    let session = self.host.session().await.hosted()?;
    session.reach_space(caller, space).await.hosted()?.ok_or(Error::NotFound)?;
    Ok(())
  }

  /// What the caller's chat list shows of each of their chats in `space`.
  pub(crate) async fn space_activity(&self, caller: &H::Caller, space: &SpaceId) -> Result<Vec<ChatActivity>> {
    let session = self.host.session().await.hosted()?;
    let chats = session.chats(caller).await.hosted()?;
    let mut runs: HashMap<String, Vec<RunUpdate>> = HashMap::new();
    for run in session.space_runs(space, &Self::statuses(RunStatus::is_active)).await.hosted()? {
      runs
        .entry(run.thread.to_string())
        .or_default()
        .push(RunUpdate::from(Shown::from(run)));
    }
    let space_id = space.to_string();
    Ok(
      chats
        .into_iter()
        .filter(|chat| chat.space_id == space_id)
        .map(|chat| ChatActivity {
          runs: runs.remove(&chat.id).unwrap_or_default(),
          chat_id: chat.id,
          preview: chat.preview,
          time: chat.time,
          unread: chat.unread,
        })
        .collect(),
    )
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
