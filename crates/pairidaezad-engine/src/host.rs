//! The engine as the bot runtime's host: its data over PostgreSQL, sealed with the content cipher and indexed for search, on a pooled
//! connection or inside a transaction of one, and the signals of the threads whose event logs gained events.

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

pub(crate) use self::{
  messages::{MessageRow, SealedBlocks, SealedTools, Spoken},
  routines::RoutineRow,
  runs::{SealedText, TaskRow},
  spelling::role_text,
};
use crate::{Credentials, Error, Identity, Result};

/// The channel each committed thread event is signalled on, with the thread's id as the payload.
const EVENTS_CHANNEL: &str = "thread_events";

/// How long the signals wait before listening again after their connection ended or listening failed.
const RELISTEN_DELAY: Duration = Duration::from_secs(1);

/// The engine's data: the database behind a pool, the cipher that seals what it stores, the index that finds messages, and the
/// models people set up.
#[derive(Clone, Debug)]
pub(crate) struct Postgres {
  pool: Pool,
  cipher: ContentCipher,
  index: SearchIndex,
  credentials: Credentials,
}

impl Postgres {
  /// The data behind `pool`, sealed with `cipher` and indexed with `index`, without accessing any of them.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex) -> Self {
    Self {
      credentials: Credentials::new(pool.clone(), cipher.clone()),
      pool,
      cipher,
      index,
    }
  }

  /// A store on a connection of the pool.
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
  /// The host over `data`, hearing of committed events through `listener`, without accessing either.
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
  /// The client, for the engine's own reads and writes in the same session or unit of work.
  pub(crate) fn client(&self) -> &C {
    &self.client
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

/// Values as the text a query that selects by them takes.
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
