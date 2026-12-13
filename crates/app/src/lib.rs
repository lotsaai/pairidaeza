//! The app's Rust code: what `app/App.tsx` imports from `pairidaeza/native`. Their
//! TypeScript declarations are generated from these types into
//! `.nsh/types/pairidaeza/native.d.ts`.

use nsh_core::prelude::*;

mod auth;
mod bootstrap;
mod documents;
mod error;
mod ids;
mod kept;
mod record;
mod search;
mod transcript;
mod union;
mod workspace;
use auth::NativeAuth;
use bootstrap::Decode;
use documents::{
  AccountDecoder, ActivityDecoder, ApprovalsDecoder, BotDecoder, ChatDecoder, ComputerDecoder, IntegrationsDecoder, MemoryDecoder,
  ModelsDecoder, OrganizationDecoder, SpaceDecoder, TemplatesDecoder, TenancyDecoder, UsageDecoder, VaultDecoder, VoiceDecoder,
  WorkspaceDecoder,
};
pub use error::{Error, Result};
use ids::Ids;
use kept::Kept;
use search::SearchDecoder;
use transcript::TranscriptDecoder;
use workspace::Workspace;

/// The crate's UI set (`nsh.json` `"rust"`).
#[native_module("pairidaeza/native")]
fn native(registry: &mut Registry) {
  registry
    .register::<Workspace>()
    .module::<NativeAuth>()
    .module::<Decode>()
    .module::<Kept>()
    .module::<Ids>()
    .module::<WorkspaceDecoder>()
    .module::<AccountDecoder>()
    .module::<BotDecoder>()
    .module::<ActivityDecoder>()
    .module::<ChatDecoder>()
    .module::<TenancyDecoder>()
    .module::<ModelsDecoder>()
    .module::<VoiceDecoder>()
    .module::<MemoryDecoder>()
    .module::<VaultDecoder>()
    .module::<UsageDecoder>()
    .module::<ComputerDecoder>()
    .module::<OrganizationDecoder>()
    .module::<SpaceDecoder>()
    .module::<ApprovalsDecoder>()
    .module::<IntegrationsDecoder>()
    .module::<TemplatesDecoder>()
    .module::<TranscriptDecoder>()
    .module::<SearchDecoder>();
}
