mod access;
mod events;
mod messages;
mod routines;
mod runs;
mod settings;
mod spelling;
mod steering;
mod threads;

use std::time::Duration;

use bot_runtime::{Host, HostTypes, Session, ThreadId, Work};
use deadpool_postgres::{Client, GenericClient, Pool, Transaction};
use futures_util::{Stream, stream};
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;
use pairidaezad_storage::{Listener, Notifications};
use protocol::{RunState, RunTrigger};
use tokio_postgres::IsolationLevel;

pub(crate) use self::{
  messages::{MessageRow, SealedBlocks, SealedTools, Spoken},
  routines::RoutineRow,
  runs::{SealedText, TaskRow},
  spelling::role_text,
};
use crate::{Credentials, Error, Identity, Result};

const EVENTS_CHANNEL: &str = "thread_events";

const RELISTEN_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Debug)]
pub(crate) struct Postgres {
  pool: Pool,
  cipher: ContentCipher,
  index: SearchIndex,
  credentials: Credentials,
}

impl Postgres {
  pub(crate) fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex, credentials: Credentials) -> Self {
    Self {
      credentials,
      pool,
      cipher,
      index,
    }
  }

  pub(crate) async fn session(&self) -> Result<PostgresStore<Client>> {
    Ok(self.store(self.pool.get().await?))
  }

  fn store<C>(&self, client: C) -> PostgresStore<C> {
    PostgresStore {
      client,
      cipher: self.cipher.clone(),
      index: self.index.clone(),
      credentials: self.credentials.clone(),
    }
  }
}

/// The bot runtime's host over the engine's data: sessions on its pool, and the signals PostgreSQL sends when a thread's events commit.
#[derive(Clone, Debug)]
pub struct PostgresHost {
  data: Postgres,
  listener: Listener,
}

impl PostgresHost {
  pub(crate) fn new(data: Postgres, listener: Listener) -> Self {
    Self { data, listener }
  }
}

impl Host for PostgresHost {
  type Error = Error;
  type Caller = Identity;
  type Session = PostgresStore<Client>;

  async fn session(&self) -> Result<Self::Session> {
    self.data.session().await
  }

  fn signals(&self) -> impl Stream<Item = ThreadId> + Send + 'static {
    let listening: (Listener, Option<Notifications>) = (self.listener.clone(), None);
    stream::unfold(listening, |(listener, mut notifications)| async move {
      loop {
        if let Some(open) = notifications.as_mut() {
          if let Some(thread) = open.recv().await {
            match thread.parse::<ThreadId>() {
              Ok(thread) => return Some((thread, (listener, notifications))),
              Err(error) => {
                tracing::warn!(%error, "a thread event named no thread");
                continue;
              }
            }
          }
          notifications = None;
          tokio::time::sleep(RELISTEN_DELAY).await;
        }
        match listener.listen(EVENTS_CHANNEL).await {
          Ok(open) => notifications = Some(open),
          Err(error) => {
            tracing::warn!(%error, "listening for thread events failed");
            tokio::time::sleep(RELISTEN_DELAY).await;
          }
        }
      }
    })
  }
}

/// The engine's data on one PostgreSQL client: a pooled connection, or a transaction on one.
#[derive(Debug)]
pub struct PostgresStore<C> {
  client: C,
  cipher: ContentCipher,
  index: SearchIndex,
  credentials: Credentials,
}

impl<C> PostgresStore<C> {
  pub(crate) fn client(&self) -> &C {
    &self.client
  }
}

impl PostgresStore<Client> {
  /// A unit of work whose reads all see the one snapshot its first statement takes (`REPEATABLE READ`). A write it makes to a row
  /// another transaction changed after that snapshot fails with a serialization failure, which the caller retries.
  pub(crate) async fn begin_snapshot(&mut self) -> Result<PostgresStore<Transaction<'_>>> {
    Ok(PostgresStore {
      client: self
        .client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await?,
      cipher: self.cipher.clone(),
      index: self.index.clone(),
      credentials: self.credentials.clone(),
    })
  }
}

impl<C: GenericClient + Send + Sync> HostTypes for PostgresStore<C> {
  type Error = Error;
  type Caller = Identity;
}

impl Session for PostgresStore<Client> {
  type Work<'a>
    = PostgresStore<Transaction<'a>>
  where
    Self: 'a;

  async fn begin(&mut self) -> Result<Self::Work<'_>> {
    Ok(PostgresStore {
      client: self.client.transaction().await?,
      cipher: self.cipher.clone(),
      index: self.index.clone(),
      credentials: self.credentials.clone(),
    })
  }
}

impl Work for PostgresStore<Transaction<'_>> {
  async fn commit(self) -> Result<()> {
    Ok(self.client.commit().await?)
  }
}

struct Texts(Vec<String>);

impl From<&[RunState]> for Texts {
  fn from(statuses: &[RunState]) -> Self {
    Self(statuses.iter().map(|status| spelling::status_text(*status).to_owned()).collect())
  }
}

impl From<&[RunTrigger]> for Texts {
  fn from(triggers: &[RunTrigger]) -> Self {
    Self(triggers.iter().map(|trigger| spelling::trigger_text(*trigger).to_owned()).collect())
  }
}
