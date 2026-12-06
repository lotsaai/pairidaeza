//! Application orchestration for tenancy and durable bot definitions.

mod bots;
mod error;
mod tenancy;
#[cfg(test)]
mod test_database;

pub use bots::{BotService, Identity};
pub use error::{Error, Result};
pub use tenancy::TenancyService;
