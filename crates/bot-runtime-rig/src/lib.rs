//! Rig adapter: the bot runtime on Rig's agent. Every rule of bot conversations and runs over the host it is given, the workers that
//! run due runs, and the model turn, for every provider Rig's registry reaches with a key, OpenAI-compatible endpoints at the address
//! their connection names, Ollama daemons, and the subscriptions people sign in to: ChatGPT and Copilot by device code, ChatGPT and
//! Claude Pro/Max by pasted redirect address. No Rig type leaves this crate.

mod ask;
mod chatgpt;
mod claude;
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
mod sign_in;
mod transcript;
mod turn;
mod wire;
mod worker;

pub(crate) use error::{Error, Result};
pub use runtime::RigRuntime;
pub use turn::{Reply, RunEnd};
