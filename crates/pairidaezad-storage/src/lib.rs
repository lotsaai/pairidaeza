//! PostgreSQL connection configuration, the keyring store, and sqlc-generated queries.

mod connection;
mod error;
mod listener;
#[allow(missing_docs, missing_debug_implementations, clippy::all, reason = "sqlc-generated code")]
mod queries;

pub use connection::{KeyringRecords, keyring_store, postgres_pool};
pub use error::{Error, Result};
pub use listener::{Listener, Notifications, listener};
pub use queries::*;
