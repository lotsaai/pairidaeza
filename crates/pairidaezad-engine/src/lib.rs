//! Application host for the bot runtime: authorization, persistence and coordination.
//!
//! Each slice owns its rows and implements the matching `bot-runtime` state trait. `coordination` holds the operations whose
//! effects cross slices.

mod access;
mod bots;
mod conversations;
mod coordination;
mod error;
mod keys;
mod messages;
#[cfg(test)]
mod test_database;

pub use access::{AccessService, Identity};
pub use bots::{BotReader, BotService};
pub use conversations::{ConversationReader, ConversationService};
pub use coordination::Coordinator;
pub use error::{Error, Result};
pub use keys::KeyService;
pub use messages::{ImportedMessage, MessageService, Sent, TranscriptService};
