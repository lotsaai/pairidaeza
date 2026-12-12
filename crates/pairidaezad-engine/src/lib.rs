//! Application host for the bot runtime: the tenancy, bots, transcripts, runs, credentials and key management services, each owning
//! its own rows, the host that gives a bot runtime its data, settings and access checks over them, and the engine that holds them and
//! the runtime, and runs the operations whose effects cross them.

mod bots;
mod conversations;
mod credentials;
mod engine;
mod error;
mod host;
mod ids;
mod keys;
mod routines;
mod runs;
mod tenancy;
#[cfg(test)]
mod test_database;
mod transcripts;

pub use bots::Bots;
pub use credentials::Credentials;
pub use engine::Engine;
pub use error::{Error, Result};
pub use host::{PostgresHost, PostgresStore};
pub use keys::KeyManagement;
pub use runs::Runs;
pub use tenancy::{Identity, Tenancy};
pub use transcripts::{ImportedMessage, Transcripts};
