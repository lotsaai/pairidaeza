//! Typed API contracts shared by clients and HTTP servers.

mod auth;
mod bots;
mod credentials;
mod error;
mod events;
mod messages;
mod search;
mod tenancy;
mod threads;

pub use auth::User;
pub use bots::{
  AvatarSet, BotDefinition, ComputerMode, CreateBot, MemoryScope, ModelSelection, ReplyMode, SaveBot, StoredBot, ThinkingLevel, ToolId,
};
pub use credentials::{
  API_KEY_MAX, CredentialPath, MODEL_BACKUPS_MAX, ModelApiProtocol, ModelAuthKind, ModelChoice, ModelConnectionSettings,
  ModelConnectionView, ModelRole, ModelRoleChoices, ModelRoles, ModelSettings, RolePath, SaveModelCredential, SpaceModelRoles, SpaceModels,
};
pub use error::{Error, Result};
pub use events::{ChatActivity, ChatEvent, ChatEventKind, EventsQuery, RunError, RunErrorKind, RunErrorRecovery, RunState, RunUpdate};
pub use messages::{
  AnswerAsk, AskAction, AskBlock, AskOutcome, AskStatus, InstructionUpdate, MESSAGE_BLOCKS_MAX, MESSAGE_REACTIONS, MESSAGE_TEXT_MAX,
  MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, MessageAuthor, MessageBlock, MessagePage, MessageRole, MessagesQuery, MetaBlock, ProgressBlock,
  ReplyPreview, STOP_WORDS, STOPPED_NOTE, SendMessage, Step, StepOutcomes, StepsBlock, TextBlock, ThreadMessage,
};
pub use search::{SEARCH_HITS_MAX, SEARCH_QUERY_MAX, SearchHit, SearchQuery, SearchResults};
pub use tenancy::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole};
pub use threads::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
