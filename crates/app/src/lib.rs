//! The app's Rust code: what `App.tsx` imports from `pairidaeza/native`. Their
//! TypeScript declarations are generated from these types into
//! `.nsh/types/pairidaeza/native.d.ts`.

use nsh_core::prelude::*;

mod auth;
mod error;
mod workspace;
use auth::NativeAuth;
pub use error::{Error, Result};
use workspace::Workspace;

/// The crate's UI set (`nsh.json` `"rust"`).
#[native_module("pairidaeza/native")]
fn native(registry: &mut Registry) {
  registry.register::<Workspace>().module::<NativeAuth>();
}
