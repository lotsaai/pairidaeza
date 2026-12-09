//! Application host for the bot runtime: the tenancy, bots, transcripts, credentials and key management services, each owning its
//! own rows and implementing the matching `bot-runtime` state trait where one exists, and the engine that holds them and runs the
//! operations whose effects cross them.

mod bots;
mod credentials;
mod engine;
mod error;
mod keys;
mod tenancy;
#[cfg(test)]
mod test_database;
mod transcripts;

pub use bots::{BotReader, Bots};
pub use credentials::Credentials;
pub use engine::Engine;
pub use error::{Error, Result};
pub use keys::KeyManagement;
pub use tenancy::{Identity, Tenancy};
pub use transcripts::{ImportedMessage, Sent, TranscriptReader, Transcripts};
