//! Every namespace's document as the server holds it, with the module that decodes a server answer into it.

mod account;
mod approvals;
mod computer;
mod integrations;
mod memory;
mod models;
mod organization;
mod space;
mod templates;
mod usage;
mod vault;
mod voice;
mod workspace;

pub(crate) use account::{AccountDecoder, Preferences};
pub(crate) use approvals::ApprovalsDecoder;
pub(crate) use computer::ComputerDecoder;
pub(crate) use integrations::{IntegrationsDecoder, IntegrationsDocument};
pub(crate) use memory::MemoryDecoder;
pub(crate) use models::ModelsDecoder;
pub(crate) use organization::OrganizationDecoder;
pub(crate) use space::SpaceDecoder;
pub(crate) use templates::{TemplatesDecoder, TemplatesDocument};
pub(crate) use usage::UsageDecoder;
pub(crate) use vault::VaultDecoder;
pub(crate) use voice::VoiceDecoder;
pub(crate) use workspace::{ActivityDecoder, BotDecoder, ChatDecoder, TenancyDecoder, WorkspaceDecoder, WorkspaceDocument};
