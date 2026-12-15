//! Application host for the bot runtime: the tenancy, bots, transcripts, runs, credentials and key management services, each owning
//! its own rows, the host that gives a bot runtime its data, settings and access checks over them, and the engine that holds them and
//! the runtime, and runs the operations whose effects cross them.

mod accounts;
mod approvals;
mod archive;
mod bot_export;
mod bots;
mod conversations;
mod credentials;
mod engine;
mod error;
mod host;
mod ids;
mod keys;
mod memory;
mod models;
mod organizations;
mod routines;
mod runs;
mod spaces;
mod tenancy;
#[cfg(test)]
mod test_database;
mod transcripts;
mod usage;
mod vault;
mod voice;

pub use accounts::Accounts;
pub use approvals::{Approvals, ApprovalsScope};
pub use bot_runtime::{PendingSignIn, SignIn};
pub use bots::Bots;
pub use credentials::{Admins, Credentials};
pub use engine::Engine;
pub use error::{Error, Result};
pub use host::{PostgresHost, PostgresStore};
pub use keys::KeyManagement;
pub use memory::{Memory, MemoryCopy, memory_providers};
pub use organizations::Organizations;
pub use runs::Runs;
pub use spaces::Spaces;
pub use tenancy::{Identity, Tenancy};
pub use transcripts::{ImportedMessage, Transcripts};
pub use usage::Usage;
pub use vault::{Vault, VaultScope};
pub use voice::{Clip, Voice, VoiceCopy};
