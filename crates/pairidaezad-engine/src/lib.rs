//! Application orchestration for durable bot definitions.

mod bots;
mod error;

pub use bots::{BotService, Owner};
pub use error::{Error, Result};
