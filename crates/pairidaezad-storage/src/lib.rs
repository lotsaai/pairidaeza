//! PostgreSQL connection configuration and sqlc-generated queries.

mod connection;
mod error;
#[allow(missing_docs, missing_debug_implementations, clippy::all, reason = "sqlc-generated code")]
mod queries;

pub use connection::postgres_pool;
pub use error::{Error, Result};
pub use queries::{
  DeleteBot, DeleteBotBuilder, DeleteBotRow, GetBot, GetBotBuilder, GetBotRow, InitializeOwner, InitializeOwnerBuilder, InitializeOwnerRow,
  InsertBot, InsertBotBuilder, InsertBotRow, InsertDefaultBot, InsertDefaultBotBuilder, InsertDefaultBotRow, ListBots, ListBotsBuilder,
  ListBotsRow, UpdateBot, UpdateBotBuilder, UpdateBotRow,
};
