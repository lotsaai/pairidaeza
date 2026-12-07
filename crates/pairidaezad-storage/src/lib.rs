//! PostgreSQL connection configuration and sqlc-generated queries.

mod connection;
mod error;
#[allow(missing_docs, missing_debug_implementations, clippy::all, reason = "sqlc-generated code")]
mod queries;

pub use connection::postgres_pool;
pub use error::{Error, Result};
pub use queries::{
  DeleteBot, DeleteBotBuilder, DeleteBotRow, DeleteGroup, DeleteGroupBuilder, DeleteGroupRow, DeleteOrganization,
  DeleteOrganizationBuilder, DeleteOrganizationRow, DeleteSection, DeleteSectionBuilder, DeleteSectionRow, DeleteSpace, DeleteSpaceBuilder,
  DeleteSpaceRow, DissolveSmallGroups, DissolveSmallGroupsBuilder, DissolveSmallGroupsRow, GetBot, GetBotBuilder, GetBotRow,
  GetOrganizationRole, GetOrganizationRoleBuilder, GetOrganizationRoleRow, GetSpaceRole, GetSpaceRoleBuilder, GetSpaceRoleRow, GetThread,
  GetThreadBuilder, GetThreadRow, GetUserId, GetUserIdBuilder, GetUserIdRow, InsertBot, InsertBotBuilder, InsertBotRow, InsertBotThread,
  InsertBotThreadBuilder, InsertBotThreadRow, InsertDefaultBot, InsertDefaultBotBuilder, InsertDefaultBotRow, InsertGroup, InsertGroupBot,
  InsertGroupBotBuilder, InsertGroupBotRow, InsertGroupBots, InsertGroupBotsBuilder, InsertGroupBotsRow, InsertGroupBuilder,
  InsertGroupRow, InsertOrganization, InsertOrganizationBuilder, InsertOrganizationMember, InsertOrganizationMemberBuilder,
  InsertOrganizationMemberRow, InsertOrganizationRow, InsertSection, InsertSectionBuilder, InsertSectionRow, InsertSpace,
  InsertSpaceBuilder, InsertSpaceMember, InsertSpaceMemberBuilder, InsertSpaceMemberRow, InsertSpaceRow, ListBots, ListBotsBuilder,
  ListBotsRow, ListChats, ListChatsBuilder, ListChatsRow, ListGroupBotIds, ListGroupBotIdsBuilder, ListGroupBotIdsRow, ListGroupBots,
  ListGroupBotsBuilder, ListGroupBotsRow, ListOrganizations, ListOrganizationsBuilder, ListOrganizationsRow, ListSections,
  ListSectionsBuilder, ListSectionsRow, ListSpaceMembers, ListSpaceMembersBuilder, ListSpaceMembersRow, ListSpaces, ListSpacesBuilder,
  ListSpacesRow, LockGroup, LockGroupBuilder, LockGroupRow, RenameOrganization, RenameOrganizationBuilder, RenameOrganizationRow,
  RenameSection, RenameSectionBuilder, RenameSectionRow, RenameSpace, RenameSpaceBuilder, RenameSpaceRow, SetThreadPositions,
  SetThreadPositionsBuilder, SetThreadPositionsRow, UpdateBot, UpdateBotBuilder, UpdateBotRow, UpsertThreadState, UpsertThreadStateBuilder,
  UpsertThreadStateRow, UpsertUser, UpsertUserBuilder, UpsertUserRow,
};
