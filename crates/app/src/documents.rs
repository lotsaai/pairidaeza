//! Every namespace's document as the server holds it, with the module that decodes a server answer into it.

mod approvals;
mod computer;
mod integrations;
mod memory;
mod models;
mod templates;
mod usage;
mod vault;
mod voice;
mod workspace;

pub(crate) use approvals::{ApprovalsDecoder, ApprovalsDocument};
pub(crate) use computer::{ComputerDecoder, ComputerDocument};
pub(crate) use integrations::{IntegrationsDecoder, IntegrationsDocument};
pub(crate) use memory::{MemoryDecoder, MemoryDocument};
pub(crate) use models::{ModelOAuthBegin, ModelsDecoder, ModelsDocument};
pub(crate) use templates::{TemplatesDecoder, TemplatesDocument};
pub(crate) use usage::{UsageDecoder, UsageDocument};
pub(crate) use vault::{VaultDecoder, VaultDocument};
pub(crate) use voice::{VoiceDecoder, VoiceDocument};
pub(crate) use workspace::{ActivityDecoder, BotDecoder, ChatDecoder, TenancyDecoder, WorkspaceDecoder, WorkspaceDocument};
