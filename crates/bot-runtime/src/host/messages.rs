use futures_core::Stream;
use protocol::{MessageBlock, MessageRole};

use super::HostTypes;
use crate::{BotId, Message, MessageId, Page, PersonId, RunId, SpaceId, ThreadId, ToolExchange};

/// A message of a transcript as the host stores it, opened: the message, its author's name, and the message it answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptEntry {
  /// The message.
  pub message: Message,
  /// The name of the person who wrote it, while they are stored.
  pub author_name: Option<String>,
  /// The message of the same thread it answers, while that message exists.
  pub quoted: Option<Quoted>,
}

/// The message another message answers, opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quoted {
  /// Who wrote it.
  pub role: MessageRole,
  /// The bot that wrote it, while the bot exists.
  pub bot: Option<BotId>,
  /// The person who wrote it, for a person's message.
  pub author: Option<PersonId>,
  /// The name of the person who wrote it, while they are stored.
  pub author_name: Option<String>,
  /// What it says.
  pub blocks: Vec<MessageBlock>,
}

/// Who wrote a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writer {
  /// The writer's role.
  pub role: MessageRole,
  /// The bot that wrote it, for a bot's message while the bot exists.
  pub bot: Option<BotId>,
}

/// A person's message to store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonMessage<'a> {
  /// The message's identifier, as the sender chose it.
  pub id: MessageId,
  /// The thread it goes to.
  pub thread: &'a ThreadId,
  /// The thread's space.
  pub space: &'a SpaceId,
  /// The person who sent it.
  pub person: &'a PersonId,
  /// What it says.
  pub blocks: &'a [MessageBlock],
  /// The message of the same thread it answers.
  pub reply_to: Option<MessageId>,
}

/// A bot's message to store: a run's reply, or a note that belongs to no run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotMessage<'a> {
  /// The message's identifier.
  pub id: MessageId,
  /// The thread it goes to.
  pub thread: &'a ThreadId,
  /// The thread's space.
  pub space: &'a SpaceId,
  /// The bot that wrote it.
  pub bot: &'a BotId,
  /// The run whose reply it is; `None` for a note.
  pub run: Option<RunId>,
  /// What it says.
  pub blocks: &'a [MessageBlock],
  /// The tools the run called and what they answered.
  pub tool_history: &'a [ToolExchange],
  /// Whether the run failed before the reply was whole.
  pub partial: bool,
}

/// The host's transcripts. The host seals what it stores and keeps its search index; the runtime reads and writes plain blocks.
pub trait MessageStore: HostTypes {
  /// The message `id`, in whichever thread it is. `None` when no message has that identifier.
  fn message(&self, id: MessageId) -> impl Future<Output = Result<Option<TranscriptEntry>, Self::Error>> + Send;

  /// Who wrote the message `id` of `thread`, without opening it. `None` when no message of the thread has that identifier.
  fn writer(&self, thread: &ThreadId, id: MessageId) -> impl Future<Output = Result<Option<Writer>, Self::Error>> + Send;

  /// The messages of `thread` from `page`, newest first. The stream ends early when the reader stops polling it. No check of who
  /// reads: the runtime checks reach first.
  fn transcript(&self, thread: &ThreadId, page: Page) -> impl Stream<Item = Result<TranscriptEntry, Self::Error>> + Send;

  /// At most `limit` messages of `thread` written after the message `after`, oldest first.
  fn messages_after(
    &self,
    thread: &ThreadId,
    after: MessageId,
    limit: u32,
  ) -> impl Future<Output = Result<Vec<Message>, Self::Error>> + Send;

  /// Stores a person's message once, sealed and indexed for search. `false`, and nothing stored, when its identifier is already
  /// stored, or when it answers a message that is not in its thread.
  fn insert_message(&self, message: &PersonMessage<'_>) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Stores a bot's message once, sealed and indexed for search, answering no message, and marks its thread unread for every member
  /// of its space, keeping the marker of a member for whom it was unread already. `false`, and nothing stored, when its identifier is
  /// already stored.
  fn write_reply(&self, message: &BotMessage<'_>) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Replaces the blocks and tool history of the message `id` of `thread`, sealed. `false` when no message of the thread has that
  /// identifier.
  fn update_message(
    &self,
    thread: &ThreadId,
    id: MessageId,
    blocks: &[MessageBlock],
    tool_history: &[ToolExchange],
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Deletes the message `id` of `thread` when `person` may delete it: anyone who reaches the thread may delete a bot's or the
  /// application's message, and a person's message only its author. `false`, and nothing deleted, when no message of the thread has
  /// that identifier or it is another person's.
  fn delete_message(&self, thread: &ThreadId, id: MessageId, person: &PersonId) -> impl Future<Output = Result<bool, Self::Error>> + Send;

  /// Deletes, in one write, every message of `thread` that `person` may delete: every bot's and the application's, and their own.
  /// Other people's messages stay.
  fn clear(&self, thread: &ThreadId, person: &PersonId) -> impl Future<Output = Result<(), Self::Error>> + Send;
}
