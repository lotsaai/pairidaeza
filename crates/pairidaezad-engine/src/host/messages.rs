use bot_runtime::{
  BotId, BotMessage, Message, MessageId, MessageStore, Page, PersonId, PersonMessage, Quoted, Role, ThreadId, ToolExchange,
  TranscriptEntry, Writer,
};
use deadpool_postgres::GenericClient;
use futures_util::{Stream, TryStreamExt, stream};
use jiff::Timestamp;
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  ClearMessages, DeleteMessage, GetMessage, GetMessageRow, GetThreadSpace, InsertMessage, ListMessages, ListMessagesAfter, ListMessagesRow,
  MarkThreadUnread, UpdateMessageBlocks,
};
use protocol::MessageBlock;
use uuid::Uuid;

use super::PostgresStore;
use crate::{Error, Result};

/// The sealed blocks of a message, as the authenticated data names them.
static BLOCKS: FieldSpec = FieldSpec::new(EntityKind::from_static("messages"), FieldName::from_static("blocks"));

/// The sealed tool history of a bot's message, as the authenticated data names it.
static TOOL_HISTORY: FieldSpec = FieldSpec::new(EntityKind::from_static("messages"), FieldName::from_static("tool_history"));

/// A message's blocks as their sealed plaintext: their JSON.
pub(crate) type SealedBlocks = JsonEncoded<Vec<MessageBlock>>;

/// A bot message's tool history as its sealed plaintext: its JSON.
pub(crate) type SealedTools = JsonEncoded<Vec<ToolExchange>>;

/// Where a message's sealed fields are stored, which is what they are sealed to: the message `id` of `thread_id` in `space_id`, each
/// as its text.
pub(crate) struct MessageRow {
  space_id: String,
  id: String,
  thread_id: String,
}

impl MessageRow {
  /// The row of the message `id` of `thread_id`, sealed under the keyring of `space_id`.
  pub(crate) fn new(space_id: Uuid, id: Uuid, thread_id: Uuid) -> Self {
    Self {
      space_id: space_id.to_string(),
      id: id.to_string(),
      thread_id: thread_id.to_string(),
    }
  }

  /// Where the message's blocks are stored.
  pub(crate) fn blocks(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Space(&self.space_id),
      field: &BLOCKS,
      row_id: &self.id,
      owner: &self.thread_id,
    }
  }

  /// Where a bot message's tool history is stored.
  pub(crate) fn tools(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Space(&self.space_id),
      field: &TOOL_HISTORY,
      row_id: &self.id,
      owner: &self.thread_id,
    }
  }
}

/// The words of a message's blocks that search finds it by: its text and its questions.
pub(crate) struct Spoken(pub(crate) Vec<String>);

impl From<&[MessageBlock]> for Spoken {
  fn from(blocks: &[MessageBlock]) -> Self {
    Self(blocks.iter().filter_map(MessageBlock::spoken).map(str::to_owned).collect())
  }
}

/// A message row with its author and the message it answers, whichever query read it.
struct Joined {
  id: Uuid,
  thread_id: Uuid,
  space_id: Uuid,
  role: String,
  blocks: Vec<u8>,
  bot_id: Option<Uuid>,
  author_user_id: Option<Uuid>,
  author_name: Option<String>,
  reply_to_message_id: Option<Uuid>,
  created_at: Timestamp,
  tool_history: Option<Vec<u8>>,
  partial: bool,
  reply: Option<JoinedReply>,
}

/// The message a reply answers, as stored.
struct JoinedReply {
  role: String,
  blocks: Vec<u8>,
  bot_id: Option<Uuid>,
  author_user_id: Option<Uuid>,
  author_name: Option<String>,
}

macro_rules! joined_from {
  ($row:ty) => {
    impl From<$row> for Joined {
      fn from(row: $row) -> Self {
        Self {
          id: row.id,
          thread_id: row.thread_id,
          space_id: row.space_id,
          role: row.role,
          blocks: row.blocks,
          bot_id: row.bot_id,
          author_user_id: row.author_user_id,
          author_name: row.author_name,
          reply_to_message_id: row.reply_to_message_id,
          created_at: row.created_at,
          tool_history: row.tool_history,
          partial: row.partial,
          reply: row.reply_role.zip(row.reply_blocks).map(|(role, blocks)| JoinedReply {
            role,
            blocks,
            bot_id: row.reply_bot_id,
            author_user_id: row.reply_author_user_id,
            author_name: row.reply_author_name,
          }),
        }
      }
    }
  };
}

joined_from!(ListMessagesRow);
joined_from!(GetMessageRow);

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// The blocks a message's sealed bytes hold, read from the message `id` of `thread_id` in `space_id`.
  pub(super) async fn open_blocks(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, sealed: Vec<u8>) -> Result<Vec<MessageBlock>> {
    let row = MessageRow::new(space_id, id, thread_id);
    let blocks: SealedBlocks = self.cipher.open(&row.blocks(), sealed).await?;
    Ok(blocks.0)
  }

  /// A bot message's tool history, opened from its sealed bytes, or none when it has none.
  async fn open_tools(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, sealed: Option<Vec<u8>>) -> Result<Vec<ToolExchange>> {
    let Some(sealed) = sealed else {
      return Ok(Vec::new());
    };
    let row = MessageRow::new(space_id, id, thread_id);
    let tools: SealedTools = self.cipher.open(&row.tools(), sealed).await?;
    Ok(tools.0)
  }

  /// `blocks` sealed under the active key version of `space_id` for the message `id` of `thread_id`.
  async fn seal_blocks(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, blocks: &[MessageBlock]) -> Result<Vec<u8>> {
    let plain = SealedBlocks::new(blocks.to_vec());
    Ok(self.cipher.seal(&MessageRow::new(space_id, id, thread_id).blocks(), &plain).await?)
  }

  /// `tools` sealed for the message `id`, or nothing when there are none.
  async fn seal_tools(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, tools: &[ToolExchange]) -> Result<Option<Vec<u8>>> {
    if tools.is_empty() {
      return Ok(None);
    }
    let plain = SealedTools::new(tools.to_vec());
    Ok(Some(
      self.cipher.seal(&MessageRow::new(space_id, id, thread_id).tools(), &plain).await?,
    ))
  }

  /// A stored message, opened.
  async fn open(&self, joined: Joined) -> Result<TranscriptEntry> {
    let blocks = self
      .open_blocks(joined.space_id, joined.id, joined.thread_id, joined.blocks)
      .await?;
    let tool_history = self
      .open_tools(joined.space_id, joined.id, joined.thread_id, joined.tool_history)
      .await?;
    let quoted = match (joined.reply_to_message_id, joined.reply) {
      (Some(parent), Some(reply)) => Some(Quoted {
        role: reply.role.parse().map_err(Error::UnknownMessageRole)?,
        blocks: self.open_blocks(joined.space_id, parent, joined.thread_id, reply.blocks).await?,
        bot: reply.bot_id.map(BotId::from),
        author: reply.author_user_id.map(PersonId::from),
        author_name: reply.author_name,
      }),
      _ => None,
    };
    Ok(TranscriptEntry {
      message: Message {
        id: MessageId::from(joined.id),
        role: joined.role.parse().map_err(Error::UnknownMessageRole)?,
        thread_id: ThreadId::from(joined.thread_id),
        blocks,
        bot_id: joined.bot_id.map(BotId::from),
        author: joined.author_user_id.map(PersonId::from),
        reply_to: joined.reply_to_message_id.map(MessageId::from),
        created_at: joined.created_at,
        tool_history,
        partial: joined.partial,
      },
      author_name: joined.author_name,
      quoted,
    })
  }
}

impl<C: GenericClient + Send + Sync> MessageStore for PostgresStore<C> {
  async fn message(&self, id: MessageId) -> Result<Option<TranscriptEntry>> {
    let Some(row) = GetMessage::builder().id(*id.as_ref()).build().query_opt(&self.client).await? else {
      return Ok(None);
    };
    self.open(Joined::from(row)).await.map(Some)
  }

  async fn writer(&self, thread: &ThreadId, id: MessageId) -> Result<Option<Writer>> {
    let Some(row) = GetMessage::builder().id(*id.as_ref()).build().query_opt(&self.client).await? else {
      return Ok(None);
    };
    if row.thread_id != *thread.as_ref() {
      return Ok(None);
    }
    Ok(Some(Writer {
      role: row.role.parse().map_err(Error::UnknownMessageRole)?,
      bot: row.bot_id.map(BotId::from),
    }))
  }

  fn transcript(&self, thread: &ThreadId, page: Page) -> impl Stream<Item = Result<TranscriptEntry>> + Send {
    stream::once(async move {
      let rows = ListMessages::builder()
        .thread_id(*thread.as_ref())
        .before(page.before.map(|id| *id.as_ref()))
        .page_limit(i64::from(page.limit))
        .build()
        .query_stream(&self.client)
        .await?;
      Ok::<_, Error>(
        rows
          .err_into::<Error>()
          .and_then(move |row| async move { self.open(Joined::from(ListMessagesRow::from_row(&row)?)).await }),
      )
    })
    .try_flatten()
  }

  async fn messages_after(&self, thread: &ThreadId, after: MessageId, limit: u32) -> Result<Vec<Message>> {
    let rows = ListMessagesAfter::builder()
      .thread_id(*thread.as_ref())
      .after(*after.as_ref())
      .page_limit(i64::from(limit))
      .build()
      .query_many(&self.client)
      .await?;
    let mut messages = Vec::with_capacity(rows.len());
    for row in rows {
      messages.push(Message {
        blocks: self.open_blocks(row.space_id, row.id, row.thread_id, row.blocks).await?,
        tool_history: self.open_tools(row.space_id, row.id, row.thread_id, row.tool_history).await?,
        id: MessageId::from(row.id),
        thread_id: ThreadId::from(row.thread_id),
        role: row.role.parse().map_err(Error::UnknownMessageRole)?,
        bot_id: row.bot_id.map(BotId::from),
        author: row.author_user_id.map(PersonId::from),
        reply_to: row.reply_to_message_id.map(MessageId::from),
        created_at: row.created_at,
        partial: row.partial,
      });
    }
    Ok(messages)
  }

  async fn insert_message(&self, message: &PersonMessage<'_>) -> Result<bool> {
    let (space, id, thread) = (*message.space.as_ref(), *message.id.as_ref(), *message.thread.as_ref());
    let sealed = self.seal_blocks(space, id, thread, message.blocks).await?;
    let tokens = self.index.tokens(space, Spoken::from(message.blocks).0).await?;
    let kinds: Vec<String> = message.blocks.iter().map(|block| block.kind().to_owned()).collect();
    let stored = InsertMessage::builder()
      .id(id)
      .role(Role::User.as_ref())
      .blocks(&sealed)
      .block_kinds(&kinds)
      .bot_id(None)
      .author_user_id(Some(*message.person.as_ref()))
      .reply_to_message_id(message.reply_to.map(|id| *id.as_ref()))
      .created_at(None)
      .search_tokens(&tokens.tokens)
      .analyzer_version(tokens.version)
      .run_id(None)
      .tool_history(None)
      .partial(false)
      .thread_id(thread)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(stored.is_some())
  }

  async fn write_reply(&self, message: &BotMessage<'_>) -> Result<bool> {
    let (space, id, thread) = (*message.space.as_ref(), *message.id.as_ref(), *message.thread.as_ref());
    let sealed = self.seal_blocks(space, id, thread, message.blocks).await?;
    let tools = self.seal_tools(space, id, thread, message.tool_history).await?;
    let tokens = self.index.tokens(space, Spoken::from(message.blocks).0).await?;
    let kinds: Vec<String> = message.blocks.iter().map(|block| block.kind().to_owned()).collect();
    let stored = InsertMessage::builder()
      .id(id)
      .role(Role::Bot.as_ref())
      .blocks(&sealed)
      .block_kinds(&kinds)
      .bot_id(Some(*message.bot.as_ref()))
      .author_user_id(None)
      .reply_to_message_id(None)
      .created_at(None)
      .search_tokens(&tokens.tokens)
      .analyzer_version(tokens.version)
      .run_id(message.run.map(|run| *run.as_ref()))
      .tool_history(tools.as_deref())
      .partial(message.partial)
      .thread_id(thread)
      .build()
      .query_opt(&self.client)
      .await?;
    if stored.is_none() {
      return Ok(false);
    }
    MarkThreadUnread::builder()
      .marker(Some(id))
      .thread_id(thread)
      .except_user_id(None)
      .build()
      .query_many(&self.client)
      .await?;
    Ok(true)
  }

  async fn update_message(&self, thread: &ThreadId, id: MessageId, blocks: &[MessageBlock], tool_history: &[ToolExchange]) -> Result<bool> {
    let thread = *thread.as_ref();
    let Some(space) = GetThreadSpace::builder().thread_id(thread).build().query_opt(&self.client).await? else {
      return Ok(false);
    };
    let sealed = self.seal_blocks(space.space_id, *id.as_ref(), thread, blocks).await?;
    let tools = self.seal_tools(space.space_id, *id.as_ref(), thread, tool_history).await?;
    let updated = UpdateMessageBlocks::builder()
      .blocks(&sealed)
      .tool_history(tools.as_deref())
      .id(*id.as_ref())
      .thread_id(thread)
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(updated.is_some())
  }

  async fn delete_message(&self, thread: &ThreadId, id: MessageId, person: &PersonId) -> Result<bool> {
    let deleted = DeleteMessage::builder()
      .id(*id.as_ref())
      .thread_id(*thread.as_ref())
      .user_id(Some(*person.as_ref()))
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(deleted.is_some())
  }

  async fn clear(&self, thread: &ThreadId, person: &PersonId) -> Result<()> {
    ClearMessages::builder()
      .thread_id(*thread.as_ref())
      .user_id(Some(*person.as_ref()))
      .build()
      .query_one(&self.client)
      .await?;
    Ok(())
  }
}
