//! Rig adapter: the bot runtime on Rig's agent. Every rule of bot conversations and runs over the host it is given, the workers that
//! run due runs, and the model turn, for every provider Rig's registry reaches with a key, OpenAI-compatible endpoints at the address
//! their connection names, and Ollama daemons. No Rig type leaves this crate.

mod ask;
mod conversations;
mod error;
mod failure;
mod follow;
mod prompt;
mod provider;
mod reasoning;
#[cfg(test)]
mod recorded;
mod reply;
mod routines;
mod rules;
mod run;
mod runtime;
mod schedule;
mod transcript;
mod turn;
mod wire;
mod worker;

pub(crate) use error::{Error, Result};
pub use runtime::RigRuntime;
pub use turn::{Reply, RunEnd};
