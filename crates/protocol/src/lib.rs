//! Typed API contracts shared by clients and HTTP servers.

mod account;
mod approvals;
mod auth;
mod bots;
mod catalog;
mod credentials;
mod devices;
mod error;
mod events;
mod memory;
mod messages;
mod models;
mod organization;
mod routines;
mod search;
mod space;
mod tenancy;
mod threads;
mod usage;
mod vault;
mod voice;

pub use account::{
  API_KEY_NAME_MAX, ApiKey, AppLocale, Appearance, CreateApiKey, CreatedApiKey, ExportQuery, ExportToken, ImportResult, ImportedSpace,
  LabFeature, LabToggle, McpClient, PROFILE_NAME_MAX, Preferences, PreferencesPatch, Profile, RenameProfile, SidebarDensity, TrustedSite,
};
pub use approvals::{
  ApprovalEffect, ApprovalMatchKind, ApprovalMode, ApprovalModeSettings, ApprovalRule, BUILTIN_TOOL_NAMES, ConnectionToolTarget,
  MAX_SPENDING_LIMIT, RECENT_PAYMENTS_MAX, SaveApprovalRule, SetApprovalMode, SetSpendingLimit, SpaceApprovals, SpendingCurrency,
  SpendingLimit, SpendingPayment, SpendingPeriod, SpendingStatus, approval_rule_effects, approval_rule_key, tool_allows_standing_approval,
};
pub use auth::User;
pub use bots::{
  AvatarSet, BotDefinition, ComputerMode, CreateBot, MemoryScope, ModelSelection, ReplyMode, SaveBot, StoredBot, ThinkingLevel, ToolId,
};
pub use catalog::{CatalogProvider, CompatiblePreset, ModelCatalog, ProbeModels, ProviderAuth, RoutingField, SignInSetup};
pub use credentials::{
  API_KEY_MAX, AccountModels, CredentialPath, DisconnectPreview, DisconnectQuery, FinishModelSignIn, ListedModel, MODEL_BACKUPS_MAX,
  ModelApiProtocol, ModelAuthKind, ModelChoice, ModelChoicePatch, ModelConnectionSettings, ModelConnectionView, ModelFacts, ModelRole,
  ModelRoleChoices, ModelRolePatch, ModelRoles, ModelSettings, ModelSetup, ModelSignIn, ModelSignInState, RoleModel, RolePath,
  RoleSaveQuery, SaveModelCredential, SignInMode, SignInPath, SignInProvider, SpaceModelRoles, SpaceModels, StartModelSignIn,
};
pub use devices::{
  ComputerSetup, DEVICE_LIMIT, DEVICE_NAME_MAX, DevicePlatform, NO_SANDBOX_PROVIDER, PairDevice, PairedDevice, UserDevice, UserDeviceList,
  UserPhone,
};
pub use error::{Error, Result};
pub use events::{
  ChatEvent, ChatEventKind, EventsQuery, RunActivity, RunError, RunErrorKind, RunErrorRecovery, RunState, RunTrigger, RunUpdate,
  RunsFilter, RunsQuery, SpaceChange,
};
pub use memory::{
  ConnectMemoryProvider, MEMORY_DOCUMENT_MAX, MEMORY_INDEX_PATH, MEMORY_SETTING_MAX, MemoryConfig, MemoryDocument, MemoryFieldKind,
  MemoryProvider, MemorySettingsCheck, MemorySettingsField, MemorySettingsOption, MemoryVisibleWhen, SaveMemoryDocument, SetMemoryScope,
  UpdateMemoryProvider, memory_document_deletable,
};
pub use messages::{
  AnswerAsk, AskAction, AskBlock, AskOutcome, AskStatus, InstructionUpdate, MESSAGE_BLOCKS_MAX, MESSAGE_REACTIONS, MESSAGE_TEXT_MAX,
  MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, MessageAuthor, MessageBlock, MessagePage, MessageRole, MessagesQuery, MetaBlock, ProgressBlock,
  ReplyPreview, STOP_WORDS, STOPPED_NOTE, SendMessage, Step, StepOutcomes, StepsBlock, TextBlock, ThreadMessage,
};
pub use models::{
  AddOrganizationModel, DeploymentModelOption, DeploymentModelProvider, DeploymentModelSettings, DeploymentModelUpdate, MediaKind,
  MediaModels, MediaOption, MediaPath, MediaSelection, MediaView, ORGANIZATION_KEY_MIN, OrganizationConnection, OrganizationModels,
  SelectOrganizationModel,
};
pub use organization::{
  ALLOWED_DOMAINS_MAX, AUDIT_PAGE_DEFAULT, AUDIT_PAGE_MAX, AllowedDomain, AllowedDomains, AuditActorType, AuditEvent, AuditEventPage,
  AuditOutcome, AuditQuery, CreateSharedLogin, INVITE_EMAIL_MAX, InvitationLink, InvitationPreview, InviteMember, JoinedOrganization,
  MemberRole, OrganizationInvitation, OrganizationMember, OrganizationMembers, PENDING_INVITATIONS_MAX, SHARED_LOGIN_BOTS_MAX,
  SetMemberRole, SetSharedLoginAgents, SharedLogin, SharedLoginAgent, SharedLoginSettings, allowed_domain, email_allowed,
  shared_login_origin,
};
pub use routines::{
  CreateRoutine, ROUTINE_INSTRUCTION_MAX, ROUTINE_NAME_MAX, ROUTINE_RUNS_PAGE_DEFAULT, ROUTINE_RUNS_PAGE_MAX, Routine, RoutineRun,
  RoutineRunsQuery, RunRoutine, SaveRoutine,
};
pub use search::{SEARCH_HITS_MAX, SEARCH_QUERY_MAX, SearchHit, SearchQuery, SearchResults};
pub use space::{
  AddSpaceMember, BOTS_EXPORT_MAX, CreateSpaceInvite, ExportBots, JoinedSpace, LeftSpace, SPACE_ALLOWED_TOOLS_MAX, SPACE_INVITES_OPEN_MAX,
  SpaceInviteLink, SpaceInvitePreview, SpaceMember, SpaceMembers, SpacePerson, SpacePolicy, SpacePolicyModel, SpacePolicyView, SpaceTool,
  SpaceToolKind, SpaceVoice, bot_export_paths,
};
pub use tenancy::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole};
pub use threads::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
pub use usage::{
  UsageBot, UsageBreakdown, UsageModel, UsageModelOption, UsagePoint, UsageQuery, UsageRange, UsageRoutine, UsageTimeUnit, UsageTotals,
};
pub use vault::{
  CardSummary, CardValue, ContactFields, LOGIN_FIELD_LIMIT, LoginField, SaveVaultItem, SpaceVault, VAULT_ALSO_ON_LIMIT,
  VAULT_IMPORT_BATCH_LIMIT, VAULT_ITEM_LIMIT, VaultAuth, VaultCard, VaultContact, VaultDestination, VaultImport, VaultImportMiss,
  VaultImportReason, VaultImportResult, VaultImportRow, VaultImportSkipped, VaultItem, VaultLogin, VaultPolicy, VaultPreview, VaultText,
  VaultValue, authenticator_key_valid, check_vault_destination, command_variable, other_site_origin, vault_import_login,
  vault_import_origin, vault_login_valid, vault_origin, vault_policy_allowed,
};
pub use voice::{
  ConnectVoice, SELF_HOSTED_VOICE, SetSpeechModel, SetVoice, SpeakVoice, VOICE_KEY_MIN, VOICE_SPEAK_MAX, VOICE_VOCABULARY_MAX,
  VoiceCatalogEntry, VoiceCredential, VoiceInfo, VoiceModelConnection, VoiceModelInfo, VoiceStatus,
};
