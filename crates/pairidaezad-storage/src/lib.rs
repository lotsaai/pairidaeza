//! PostgreSQL connection configuration, the keyring store, and sqlc-generated queries.

mod connection;
mod error;
#[allow(missing_docs, missing_debug_implementations, clippy::all, reason = "sqlc-generated code")]
mod queries;

pub use connection::{KeyringRecords, keyring_store, postgres_pool};
pub use error::{Error, Result};
pub use queries::{
  ClearMessages, ClearMessagesBuilder, ClearMessagesRow, CountIndexedMessages, CountIndexedMessagesBuilder, CountIndexedMessagesRow,
  CountMatchingMessages, CountMatchingMessagesBuilder, CountMatchingMessagesRow, DeleteBot, DeleteBotBuilder, DeleteBotRow, DeleteGroup,
  DeleteGroupBuilder, DeleteGroupRow, DeleteMessage, DeleteMessageBuilder, DeleteMessageRow, DeleteModelCredential,
  DeleteModelCredentialBuilder, DeleteModelCredentialRow, DeleteOrganization, DeleteOrganizationBuilder, DeleteOrganizationRow,
  DeleteSection, DeleteSectionBuilder, DeleteSectionRow, DeleteSpace, DeleteSpaceBuilder, DeleteSpaceRow, DissolveSmallGroups,
  DissolveSmallGroupsBuilder, DissolveSmallGroupsRow, GetBot, GetBotBuilder, GetBotRow, GetMessage, GetMessageBuilder, GetMessageRow,
  GetModelCredential, GetModelCredentialBuilder, GetModelCredentialRow, GetOrganizationRole, GetOrganizationRoleBuilder,
  GetOrganizationRoleRow, GetSpaceRole, GetSpaceRoleBuilder, GetSpaceRoleRow, GetThread, GetThreadBuilder, GetThreadOwner,
  GetThreadOwnerBuilder, GetThreadOwnerRow, GetThreadRow, GetUserId, GetUserIdBuilder, GetUserIdRow, InsertBot, InsertBotBuilder,
  InsertBotRow, InsertBotThread, InsertBotThreadBuilder, InsertBotThreadRow, InsertDefaultBot, InsertDefaultBotBuilder,
  InsertDefaultBotRow, InsertGroup, InsertGroupBot, InsertGroupBotBuilder, InsertGroupBotRow, InsertGroupBots, InsertGroupBotsBuilder,
  InsertGroupBotsRow, InsertGroupBuilder, InsertGroupRow, InsertMessage, InsertMessageBuilder, InsertMessageRow, InsertOrganization,
  InsertOrganizationBuilder, InsertOrganizationMember, InsertOrganizationMemberBuilder, InsertOrganizationMemberRow, InsertOrganizationRow,
  InsertSection, InsertSectionBuilder, InsertSectionRow, InsertSpace, InsertSpaceBuilder, InsertSpaceMember, InsertSpaceMemberBuilder,
  InsertSpaceMemberRow, InsertSpaceRow, ListBots, ListBotsBuilder, ListBotsRow, ListChats, ListChatsBuilder, ListChatsRow, ListGroupBotIds,
  ListGroupBotIdsBuilder, ListGroupBotIdsRow, ListGroupBots, ListGroupBotsBuilder, ListGroupBotsRow, ListKeyringsAfter,
  ListKeyringsAfterBuilder, ListKeyringsAfterRow, ListLatestSpoken, ListLatestSpokenBuilder, ListLatestSpokenRow, ListMessages,
  ListMessagesBuilder, ListMessagesRow, ListOrganizations, ListOrganizationsBuilder, ListOrganizationsRow, ListSealedMessages,
  ListSealedMessagesBuilder, ListSealedMessagesRow, ListSealedModelCredentials, ListSealedModelCredentialsBuilder,
  ListSealedModelCredentialsRow, ListSearchCandidates, ListSearchCandidatesBuilder, ListSearchCandidatesRow, ListSections,
  ListSectionsBuilder, ListSectionsRow, ListSpaceMembers, ListSpaceMembersBuilder, ListSpaceMembersRow, ListSpaces, ListSpacesBuilder,
  ListSpacesRow, ListUnindexedMessages, ListUnindexedMessagesBuilder, ListUnindexedMessagesRow, LockGroup, LockGroupBuilder, LockGroupRow,
  RenameOrganization, RenameOrganizationBuilder, RenameOrganizationRow, RenameSection, RenameSectionBuilder, RenameSectionRow, RenameSpace,
  RenameSpaceBuilder, RenameSpaceRow, ResealMessageBlocks, ResealMessageBlocksBuilder, ResealMessageBlocksRow, ResealModelCredential,
  ResealModelCredentialBuilder, ResealModelCredentialRow, SetThreadPositions, SetThreadPositionsBuilder, SetThreadPositionsRow, UpdateBot,
  UpdateBotBuilder, UpdateBotRow, UpdateMessageBlocks, UpdateMessageBlocksBuilder, UpdateMessageBlocksRow, UpdateMessageSearchTokens,
  UpdateMessageSearchTokensBuilder, UpdateMessageSearchTokensRow, UpsertModelCredential, UpsertModelCredentialBuilder,
  UpsertModelCredentialRow, UpsertThreadState, UpsertThreadStateBuilder, UpsertThreadStateRow, UpsertUser, UpsertUserBuilder,
  UpsertUserRow,
};
