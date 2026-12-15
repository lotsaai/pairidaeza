//! What a host gives a bot runtime: its data, its settings and its access checks, on a session or inside a unit of work.

mod access;
mod events;
mod messages;
mod routines;
mod runs;
mod settings;
mod steering;
mod threads;

use std::error::Error;

use futures_core::Stream;

pub use self::{
  access::{Access, Reach},
  events::EventStore,
  messages::{BotMessage, MessageStore, PersonMessage, Quoted, TranscriptEntry, Writer},
  routines::RoutineStore,
  runs::{ActivityRun, BotRun, Claimed, FiredRoutine, MessageRun, ModelUsage, NewRun, RetryableRun, RunStore, RunSummary, WaitingAsk},
  settings::{Credential, HeldModel, Member, ModelConnection, ModelPin, ModelStart, ProviderAccess, Settings},
  steering::{Held, SteeringStore},
  threads::{LockedThread, ThreadStore},
};
use crate::ThreadId;

/// The types every part of a host's data shares: its failure, and who acts.
pub trait HostTypes: Send + Sync {
  /// The host's failure.
  type Error: Error + Send + Sync + 'static;
  /// Who acts, as the host verified them.
  type Caller: Clone + Send + Sync + 'static;
}

/// The application a bot runtime runs in. It gives the runtime its data, its settings and its access checks.
pub trait Host: Send + Sync + 'static {
  /// The host's failure.
  type Error: Error + Send + Sync + 'static;
  /// Who acts, as the host verified them.
  type Caller: Clone + Send + Sync + 'static;
  /// One connection to the host's data: reads, and writes that each commit alone.
  type Session: Session<Error = Self::Error, Caller = Self::Caller>;

  /// Opens a session.
  fn session(&self) -> impl Future<Output = Result<Self::Session, Self::Error>> + Send;

  /// The threads whose event logs gained events, from every process, as they commit.
  fn signals(&self) -> impl Stream<Item = ThreadId> + Send + 'static;
}

/// A session, on which several reads and writes can commit together.
pub trait Session: Store {
  /// Reads and writes that commit together or not at all.
  type Work<'a>: Work<Error = Self::Error, Caller = Self::Caller>
  where
    Self: 'a;

  /// Starts a unit of work on this session.
  fn begin(&mut self) -> impl Future<Output = Result<Self::Work<'_>, Self::Error>> + Send;
}

/// A unit of work. Dropping it without `commit` undoes it.
pub trait Work: Store {
  /// Commits every read and write of the unit of work together.
  fn commit(self) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

/// Everything a runtime reads and writes, on a session or inside a unit of work.
pub trait Store: Access + Settings + ThreadStore + MessageStore + RunStore + SteeringStore + EventStore + RoutineStore {}

impl<T> Store for T where T: Access + Settings + ThreadStore + MessageStore + RunStore + SteeringStore + EventStore + RoutineStore {}
