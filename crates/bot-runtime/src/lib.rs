//! Bot runtime: the bot domain and the state a bot run needs from its host.
//!
//! Bot definitions are the shared `protocol` types; this crate adds bots, conversation types and the typed state-access traits the
//! host implements. It knows nothing of HTTP handling, authorization or persistence.

mod bots;
mod conversations;
mod ids;

pub use bots::{Bot, BotState, default_bot};
pub use conversations::{ConversationState, Thread, ThreadKind};
pub use ids::{BotId, ThreadId};
