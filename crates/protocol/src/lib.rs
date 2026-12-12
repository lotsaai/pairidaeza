//! Typed API contracts shared by clients and HTTP servers.

mod auth;
mod bots;
mod credentials;
mod error;
mod events;
mod messages;
mod routines;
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
pub use events::{
  ChatEvent, ChatEventKind, EventsQuery, RunActivity, RunError, RunErrorKind, RunErrorRecovery, RunState, RunTrigger, RunUpdate,
  RunsFilter, RunsQuery, SpaceChange,
};
pub use messages::{
  AnswerAsk, AskAction, AskBlock, AskOutcome, AskStatus, InstructionUpdate, MESSAGE_BLOCKS_MAX, MESSAGE_REACTIONS, MESSAGE_TEXT_MAX,
  MESSAGES_PAGE_DEFAULT, MESSAGES_PAGE_MAX, MessageAuthor, MessageBlock, MessagePage, MessageRole, MessagesQuery, MetaBlock, ProgressBlock,
  ReplyPreview, STOP_WORDS, STOPPED_NOTE, SendMessage, Step, StepOutcomes, StepsBlock, TextBlock, ThreadMessage,
};
pub use routines::{
  CreateRoutine, ROUTINE_INSTRUCTION_MAX, ROUTINE_NAME_MAX, ROUTINE_RUNS_PAGE_DEFAULT, ROUTINE_RUNS_PAGE_MAX, Routine, RoutineRun,
  RoutineRunsQuery, RunRoutine, SaveRoutine,
};
pub use search::{SEARCH_HITS_MAX, SEARCH_QUERY_MAX, SearchHit, SearchQuery, SearchResults};
pub use tenancy::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole};
pub use threads::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
