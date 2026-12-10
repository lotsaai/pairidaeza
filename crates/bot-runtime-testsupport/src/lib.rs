//! Test support for hosts of the bot runtime: model flows recorded once from the provider the test configuration names and replayed
//! through Rig's own client, and the verifications a host runs to prove the runtime works over its data.
//!
//! A host's tests implement [`Workbench`] over an isolated copy of their data and call each method of [`Verifications`] from a test
//! of their own. No model is scripted: every reply a verification reads is one the provider gave when the flow was recorded.

mod recorded;
mod verifications;
mod workbench;

pub use recorded::Recorded;
pub use verifications::Verifications;
pub use workbench::{Member, Workbench};
