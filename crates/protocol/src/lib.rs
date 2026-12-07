//! Typed API contracts shared by clients and HTTP servers.

mod auth;
mod bots;
mod tenancy;
mod threads;

pub use auth::User;
pub use bots::{
  AvatarSet, BotDefinition, ComputerMode, CreateBot, MemoryScope, ModelSelection, ReplyMode, SaveBot, StoredBot, ThinkingLevel, ToolId,
};
pub use tenancy::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole};
pub use threads::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
