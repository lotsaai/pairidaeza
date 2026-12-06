//! PostgreSQL connection configuration and sqlc-generated queries.

mod connection;
mod error;
#[allow(missing_docs, missing_debug_implementations, clippy::all, reason = "sqlc-generated code")]
mod queries;

pub use connection::postgres_pool;
pub use error::{Error, Result};
pub use queries::{
  DeleteBot, DeleteBotBuilder, DeleteBotRow, DeleteOrganization, DeleteOrganizationBuilder, DeleteOrganizationRow, DeleteSpace,
  DeleteSpaceBuilder, DeleteSpaceRow, GetBot, GetBotBuilder, GetBotRow, GetOrganizationRole, GetOrganizationRoleBuilder,
  GetOrganizationRoleRow, GetSpaceRole, GetSpaceRoleBuilder, GetSpaceRoleRow, GetUserId, GetUserIdBuilder, GetUserIdRow, InsertBot,
  InsertBotBuilder, InsertBotRow, InsertDefaultBot, InsertDefaultBotBuilder, InsertDefaultBotRow, InsertOrganization,
  InsertOrganizationBuilder, InsertOrganizationMember, InsertOrganizationMemberBuilder, InsertOrganizationMemberRow, InsertOrganizationRow,
  InsertSpace, InsertSpaceBuilder, InsertSpaceMember, InsertSpaceMemberBuilder, InsertSpaceMemberRow, InsertSpaceRow, ListBots,
  ListBotsBuilder, ListBotsRow, ListOrganizations, ListOrganizationsBuilder, ListOrganizationsRow, ListSpaceMembers,
  ListSpaceMembersBuilder, ListSpaceMembersRow, ListSpaces, ListSpacesBuilder, ListSpacesRow, RenameOrganization,
  RenameOrganizationBuilder, RenameOrganizationRow, RenameSpace, RenameSpaceBuilder, RenameSpaceRow, UpdateBot, UpdateBotBuilder,
  UpdateBotRow, UpsertUser, UpsertUserBuilder, UpsertUserRow,
};
