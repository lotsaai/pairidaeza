//! Bot runtime: the bot domain, the contract of a runtime that runs bot-based conversations, and what it needs from its host.
//!
//! Bot definitions and message blocks are the shared `protocol` types; this crate adds bots, conversation and message types, the
//! run state machine, each thread's events, the tools a host offers bots, the traits a host implements to give a runtime its data,
//! settings and access checks, and the trait the application calls a runtime through. It holds no behaviour: no HTTP handling,
//! authorization or persistence.

mod bots;
mod conversations;
mod error;
mod events;
mod host;
mod ids;
mod messages;
mod operations;
mod routines;
mod runs;
mod tools;

pub use bots::Bot;
pub use conversations::{Thread, ThreadKind};
pub use error::{Error, Result};
pub use events::{EventKind, Logged, ThreadEvent};
pub use host::{
  Access, ActivityRun, BotMessage, BotRun, BotThreadsLocked, Claimed, Credential, EventStore, FiredRoutine, Held, HeldModel, Host,
  HostTypes, LockedThread, Member, MessageRun, MessageStore, ModelConnection, ModelPin, ModelStart, ModelUsage, NewRun, PersonMessage,
  ProviderAccess, Quoted, Reach, RetryableRun, RoutineStore, RunStore, RunSummary, Session, Settings, SteeringStore, Store, ThreadStore,
  TranscriptEntry, WaitingAsk, Work, Writer,
};
pub use ids::{BotId, ConnectionId, PersonId, RoutineId, SpaceId, ThreadId};
pub use messages::{Message, MessageId, Page};
pub use operations::{BrowserSignIn, DeviceSignIn, PendingSignIn, Routines, Runtime, Sent, SignIn};
pub use routines::{Fire, Routine, RoutineDraft, RoutineRun, Schedule};
pub use runs::{
  CANCELLABLE, Cancellable, Cancelled, Completed, Failed, Fence, Lease, Queued, Run, RunFailure, RunId, Running, State, WaitingInput,
  WorkerId,
};
pub use tools::{Tool, ToolCall, ToolExchange, ToolRefusal};
