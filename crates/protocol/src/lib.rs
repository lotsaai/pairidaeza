//! Typed API contracts shared by clients and HTTP servers.

mod auth;
mod bots;
mod messages;
mod tenancy;
mod threads;

pub use auth::User;
pub use bots::{
  AvatarSet, BotDefinition, ComputerMode, CreateBot, MemoryScope, ModelSelection, ReplyMode, SaveBot, StoredBot, ThinkingLevel, ToolId,
};
pub use messages::{
  AnswerAsk, AskAction, AskBlock, AskOutcome, AskStatus, InstructionUpdate, MESSAGE_BLOCKS_MAX, MESSAGE_TEXT_MAX, MESSAGES_PAGE_DEFAULT,
  MESSAGES_PAGE_MAX, MessageAuthor, MessageBlock, MessagePage, MessageRole, MessagesQuery, MetaBlock, ProgressBlock, ReplyPreview,
  SendMessage, Step, StepOutcomes, StepsBlock, TextBlock, ThreadMessage,
};
pub use tenancy::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole};
pub use threads::{Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
