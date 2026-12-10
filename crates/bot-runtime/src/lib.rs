//! Bot runtime: the bot domain and the state a bot run needs from its host.
//!
//! Bot definitions and message blocks are the shared `protocol` types; this crate adds bots, conversation and message types and the
//! typed state-access traits the host implements. It knows nothing of HTTP handling, authorization or persistence.

mod bots;
mod conversations;
mod error;
mod ids;
mod messages;
mod runs;

pub use bots::{Bot, BotState, default_bot};
pub use conversations::{ConversationState, Thread, ThreadKind};
pub use error::{Error, Result};
pub use ids::{BotId, ThreadId};
pub use messages::{Message, MessageId, MessageState, Page, Role};
pub use runs::{Cancelled, Completed, Failed, FailureKind, Fence, Lease, Queued, Run, RunId, Running, WaitingInput, WorkerId};
