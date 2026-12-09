//! Messages: a thread's transcript, sealed at rest under its space's data key and indexed for search.

use std::{collections::HashMap, time::Duration, time::SystemTime};

use bot_runtime::{BotId, Message, MessageId, MessageState, Page, Role, ThreadId};
use deadpool_postgres::GenericClient;
use futures_util::{Stream, TryStreamExt, stream};
use jiff::Timestamp;
use pairidaeza_cipher::{EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaeza_search::ANALYZER_VERSION;
use pairidaezad_storage::{
  ClearMessages, DeleteMessage, GetMessage, GetMessageRow, GetThreadOwner, InsertMessage, ListLatestSpoken, ListMessages, ListMessagesRow,
  ListSealedMessages, ListUnindexedMessages, ResealMessageBlocks, UpdateMessageBlocks, UpdateMessageSearchTokens,
};
use protocol::{
  AnswerAsk, AskStatus, MESSAGES_PAGE_DEFAULT, MessageAuthor, MessageBlock, MessagePage, MessageRole, MessagesQuery, ReplyPreview,
  SendMessage, ThreadMessage,
};
use serde::Deserialize;
use uuid::Uuid;

use super::{TranscriptReader, Transcripts};
use crate::{Error, Identity, Result};

/// The sealed blocks of a message, as the authenticated data names them.
static BLOCKS: FieldSpec = FieldSpec::new(EntityKind::from_static("messages"), FieldName::from_static("blocks"));

/// A message's blocks as their sealed plaintext: their JSON.
type SealedBlocks = JsonEncoded<Vec<MessageBlock>>;

/// How far a new message's identifier may be from the server's clock, in milliseconds.
const ID_CLOCK_WINDOW_MILLIS: u64 = 5 * 60 * 1000;

/// How many characters a chat's preview keeps.
const CHAT_PREVIEW_CHARS: usize = 120;

/// How many characters a reply's preview of the message it answers keeps.
const REPLY_PREVIEW_CHARS: usize = 200;

/// How many messages one page of resealing or re-indexing reads.
const PAGE: i64 = 500;

/// What a chat's latest message with words says, and when it was written.
#[derive(Debug)]
pub(super) struct Preview {
  pub(super) text: String,
  pub(super) time: String,
}

/// A message as the caller sends it, once accepted: the message as stored, and whether this request stored it.
#[derive(Debug)]
pub struct Sent {
  /// The message.
  pub message: ThreadMessage,
  /// `false` when the identifier was already stored by an earlier request, which this one repeated.
  pub created: bool,
}

/// A thread the caller reaches, and who the caller is in it.
struct Reach {
  space_id: String,
  user_id: String,
}

/// A message row with its author and the message it answers, whichever query read it.
struct Joined {
  id: Uuid,
  thread_id: String,
  space_id: String,
  role: String,
  blocks: Vec<u8>,
  bot_id: Option<String>,
  author_user_id: Option<String>,
  author_name: Option<String>,
  reply_to_message_id: Option<Uuid>,
  created_at: SystemTime,
  reply: Option<JoinedReply>,
}

/// The message a reply answers, as stored.
struct JoinedReply {
  role: String,
  blocks: Vec<u8>,
  bot_id: Option<String>,
  author_user_id: Option<String>,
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

/// A message opened: the domain message, its author's name, and the message it answers.
struct Stored {
  message: Message,
  author: Option<MessageAuthor>,
  mine: bool,
  reply: Option<Answered>,
}

/// The message a reply answers, opened.
struct Answered {
  role: Role,
  bot_id: Option<String>,
  author: Option<MessageAuthor>,
  mine: bool,
  blocks: Vec<MessageBlock>,
}

/// Whether a message is the caller's: a user's message that the caller wrote.
fn is_mine(role: Role, author_user_id: Option<&str>, user_id: &str) -> bool {
  role == Role::User && author_user_id == Some(user_id)
}

fn author(id: Option<String>, name: Option<String>) -> Option<MessageAuthor> {
  id.zip(name).map(|(id, name)| MessageAuthor { id, name })
}

/// Where a message's blocks are stored, which is what they are sealed to: the message `id` of `thread_id` in `space_id`.
fn blocks_location<'a>(space_id: &'a str, id: &'a str, thread_id: &'a str) -> Location<'a> {
  Location {
    keyring: Keyring::Space(space_id),
    field: &BLOCKS,
    row_id: id,
    owner: thread_id,
  }
}

/// The words of a message's blocks that search finds it by: its text and its questions.
pub(super) fn spoken(blocks: &[MessageBlock]) -> Vec<String> {
  blocks.iter().filter_map(MessageBlock::spoken).map(str::to_owned).collect()
}

/// The first words a message says, on one line, cut to `max` characters.
fn snippet(blocks: &[MessageBlock], max: usize) -> String {
  let words = blocks.iter().find_map(MessageBlock::spoken).unwrap_or_default();
  let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
  if line.chars().count() <= max {
    return line;
  }
  let mut cut: String = line.chars().take(max.saturating_sub(1)).collect();
  cut.push('…');
  cut
}

pub(super) fn timestamp(time: SystemTime) -> Result<String> {
  Ok(Timestamp::try_from(time)?.to_string())
}

impl Stored {
  fn into_wire(self) -> Result<ThreadMessage> {
    let Self {
      message,
      author,
      mine,
      reply,
    } = self;
    Ok(ThreadMessage {
      id: message.id.to_string(),
      thread_id: message.thread_id.into_string(),
      role: message.role.into(),
      blocks: message.blocks,
      bot_id: message.bot_id.map(BotId::into_string),
      author,
      mine,
      reply_to_message_id: message.reply_to.map(|id| id.to_string()),
      reply_preview: reply.map(|reply| ReplyPreview {
        role: reply.role.into(),
        bot_id: reply.bot_id,
        author: reply.author,
        mine: reply.mine,
        text: snippet(&reply.blocks, REPLY_PREVIEW_CHARS),
      }),
      created_at: timestamp(message.created_at)?,
    })
  }
}

/// A message of a transcript brought in from outside the API, such as the transcripts a fresh test workspace starts with. Identifiers
/// order the transcript; `minutes_ago` dates the message relative to the import.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportedMessage {
  /// The message's UUIDv7 identifier.
  pub id: String,
  /// The thread it belongs to.
  pub thread_id: String,
  /// Who wrote it.
  pub role: MessageRole,
  /// The bot that wrote it, for a bot's message.
  #[serde(default)]
  pub bot_id: Option<String>,
  /// What it says.
  pub blocks: Vec<MessageBlock>,
  /// The message of the same thread it answers.
  #[serde(default)]
  pub reply_to_message_id: Option<String>,
  /// How long before the import the message was written, in minutes.
  pub minutes_ago: u32,
}

impl Transcripts {
  /// The blocks a message's sealed bytes hold, read from the message `id` of `thread_id` in `space_id`.
  pub(super) async fn open_blocks(&self, space_id: &str, id: &Uuid, thread_id: &str, sealed: Vec<u8>) -> Result<Vec<MessageBlock>> {
    let id = id.to_string();
    let blocks: SealedBlocks = self.cipher.open(&blocks_location(space_id, &id, thread_id), sealed).await?;
    Ok(blocks.0)
  }

  /// `blocks` sealed under the active key version of `space_id` for the message `id` of `thread_id`.
  async fn seal_blocks(&self, space_id: &str, id: &str, thread_id: &str, blocks: &[MessageBlock]) -> Result<Vec<u8>> {
    let plain = SealedBlocks::new(blocks.to_vec());
    Ok(self.cipher.seal(&blocks_location(space_id, id, thread_id), &plain).await?)
  }

  /// Open a message for the caller whose stored user id is `user_id`.
  async fn open(&self, joined: Joined, user_id: &str) -> Result<Stored> {
    let blocks = self
      .open_blocks(&joined.space_id, &joined.id, &joined.thread_id, joined.blocks)
      .await?;
    let reply = match (joined.reply_to_message_id, joined.reply) {
      (Some(parent), Some(reply)) => {
        let reply_role: Role = reply.role.parse().map_err(Error::UnknownMessageRole)?;
        Some(Answered {
          role: reply_role,
          blocks: self.open_blocks(&joined.space_id, &parent, &joined.thread_id, reply.blocks).await?,
          bot_id: reply.bot_id,
          mine: is_mine(reply_role, reply.author_user_id.as_deref(), user_id),
          author: author(reply.author_user_id, reply.author_name),
        })
      }
      _ => None,
    };
    let message_role: Role = joined.role.parse().map_err(Error::UnknownMessageRole)?;
    Ok(Stored {
      mine: is_mine(message_role, joined.author_user_id.as_deref(), user_id),
      message: Message {
        id: MessageId::from(joined.id),
        role: message_role,
        thread_id: ThreadId::from(joined.thread_id),
        blocks,
        bot_id: joined.bot_id.map(BotId::from),
        author_user_id: joined.author_user_id.clone(),
        reply_to: joined.reply_to_message_id.map(MessageId::from),
        created_at: joined.created_at,
      },
      author: author(joined.author_user_id, joined.author_name),
      reply,
    })
  }

  /// The previews of the listed threads that have a message with words, keyed by thread.
  pub(super) async fn previews(&self, client: &impl GenericClient, thread_ids: &[String]) -> Result<HashMap<String, Preview>> {
    if thread_ids.is_empty() {
      return Ok(HashMap::new());
    }
    let mut previews = HashMap::new();
    for row in ListLatestSpoken::builder()
      .thread_ids(thread_ids)
      .build()
      .query_many(client)
      .await?
    {
      let blocks = self.open_blocks(&row.space_id, &row.id, &row.thread_id, row.blocks).await?;
      let preview = Preview {
        text: snippet(&blocks, CHAT_PREVIEW_CHARS),
        time: timestamp(row.created_at)?,
      };
      previews.insert(row.thread_id, preview);
    }
    Ok(previews)
  }

  /// Store imported messages, in order, sealed like sent ones. A person's message is written by the user whose personal
  /// organization holds the thread. A message whose identifier is already stored is left as it is, so importing again changes
  /// nothing.
  ///
  /// # Errors
  /// Returns not found for a thread outside a personal organization, an invalid-message-id error for an identifier that is not a
  /// UUIDv7, an invalid relationship for a reply to a message that is not in the thread, or a database, encryption or serialization
  /// error.
  pub async fn import(&self, messages: &[ImportedMessage]) -> Result<()> {
    let client = self.pool.get().await?;
    for message in messages {
      let owner = GetThreadOwner::builder()
        .id(&message.thread_id)
        .build()
        .query_opt(&client)
        .await?
        .ok_or(Error::NotFound)?;
      let user_id = owner.user_id.ok_or(Error::NotFound)?;
      let id = MessageId::parse(&message.id)?;
      let reply_to = message.reply_to_message_id.as_deref().map(MessageId::parse).transpose()?;
      let written = SystemTime::now()
        .checked_sub(Duration::from_secs(u64::from(message.minutes_ago).saturating_mul(60)))
        .ok_or(Error::ImportedTime)?;
      let sealed = self
        .seal_blocks(&owner.space_id, &id.to_string(), &message.thread_id, &message.blocks)
        .await?;
      let tokens = self.index.tokens(&owner.space_id, spoken(&message.blocks)).await?;
      let kinds: Vec<String> = message.blocks.iter().map(|block| block.kind().to_owned()).collect();
      let role = Role::from(message.role);
      InsertMessage::builder()
        .id(*id.as_uuid())
        .role(role.as_str())
        .blocks(&sealed)
        .block_kinds(&kinds)
        .bot_id(message.bot_id.as_deref())
        .author_user_id((role == Role::User).then_some(user_id.as_str()))
        .reply_to_message_id(reply_to.map(|id| *id.as_uuid()))
        .created_at(Some(&written))
        .search_tokens(&tokens.tokens)
        .analyzer_version(tokens.version)
        .thread_id(&message.thread_id)
        .build()
        .query_opt(&client)
        .await?;
      if GetMessage::builder().id(*id.as_uuid()).build().query_opt(&client).await?.is_none() {
        return Err(Error::InvalidRelationship);
      }
    }
    Ok(())
  }

  /// Seal again, under its space's active data key version, every message sealed under another. Answers how many messages were
  /// sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a message does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedMessages::builder()
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some(last.id);
      for row in rows {
        let id = row.id.to_string();
        let location = blocks_location(&row.space_id, &id, &row.thread_id);
        let Some(sealed) = self.cipher.reseal::<SealedBlocks>(&location, row.blocks.clone()).await? else {
          continue;
        };
        // A message changed since it was read was sealed by its writer under the active version already.
        let replaced = ResealMessageBlocks::builder()
          .blocks(&sealed)
          .id(row.id)
          .previous(&row.blocks)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }

  /// Index again, under the current analyzer, every message indexed under another or not at all, so that a new analyzer version
  /// finds stored messages by the forms it computes. Answers how many messages were indexed.
  ///
  /// # Errors
  /// Returns a database error, a cipher error when a message does not open or a beacon cannot be computed, or an analysis error.
  pub async fn reindex(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut indexed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListUnindexedMessages::builder()
        .analyzer_version(ANALYZER_VERSION)
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(indexed);
      };
      after = Some(last.id);
      for row in rows {
        let blocks = self.open_blocks(&row.space_id, &row.id, &row.thread_id, row.blocks.clone()).await?;
        let tokens = self.index.tokens(&row.space_id, spoken(&blocks)).await?;
        // A message whose blocks changed since they were read keeps its tokens; the next run reads it again.
        let updated = UpdateMessageSearchTokens::builder()
          .search_tokens(&tokens.tokens)
          .analyzer_version(tokens.version)
          .id(row.id)
          .previous(&row.blocks)
          .build()
          .query_opt(&client)
          .await?;
        if updated.is_some() {
          indexed = indexed.saturating_add(1);
        }
      }
    }
  }

  /// The thread, when the caller reaches it through membership of its space.
  async fn reach(&self, client: &impl GenericClient, caller: &Identity, thread_id: &str) -> Result<Reach> {
    let row = self.thread(client, caller, thread_id).await?.ok_or(Error::NotFound)?;
    Ok(Reach {
      space_id: row.space_id,
      user_id: row.user_id,
    })
  }

  /// The messages of a thread the caller reaches, newest first, opened.
  fn rows(&self, caller: &Identity, thread_id: &ThreadId, page: Page) -> impl Stream<Item = Result<Stored>> + Send {
    stream::once(self.open_rows(caller, thread_id, page)).try_flatten()
  }

  async fn open_rows(&self, caller: &Identity, thread_id: &ThreadId, page: Page) -> Result<impl Stream<Item = Result<Stored>> + Send + '_> {
    let client = self.pool.get().await?;
    let reach = self.reach(&client, caller, thread_id.as_str()).await?;
    let rows = ListMessages::builder()
      .thread_id(thread_id.as_str())
      .before(page.before.map(|id| *id.as_uuid()))
      .page_limit(i64::from(page.limit))
      .build()
      .query_stream(&client)
      .await?;
    let user_id = reach.user_id;
    Ok(rows.err_into::<Error>().and_then(move |row| {
      // The stream holds the connection until it ends, so the pool does not hand it out mid-read.
      let _connection = &client;
      let user_id = user_id.clone();
      async move { self.open(Joined::from(ListMessagesRow::from_row(&row)?), &user_id).await }
    }))
  }

  /// A page of the transcript of a thread the caller reaches, newest message first.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, an invalid-message-id error for a malformed cursor, or a database,
  /// decryption or stored-data error.
  pub async fn page(&self, caller: &Identity, thread_id: &str, query: MessagesQuery) -> Result<MessagePage> {
    let before = query.before.as_deref().map(MessageId::parse).transpose()?;
    let limit = usize::try_from(query.limit.unwrap_or(MESSAGES_PAGE_DEFAULT))?;
    // One more than the page, to learn whether an older page exists.
    let wanted = u32::try_from(limit.saturating_add(1)).unwrap_or(u32::MAX);
    let thread_id = ThreadId::from(thread_id.to_owned());
    let mut stored: Vec<Stored> = self.rows(caller, &thread_id, Page { before, limit: wanted }).try_collect().await?;
    let older = stored.len() > limit;
    stored.truncate(limit);
    let next_cursor = stored.last().filter(|_| older).map(|oldest| oldest.message.id.to_string());
    Ok(MessagePage {
      messages: stored.into_iter().map(Stored::into_wire).collect::<Result<_>>()?,
      next_cursor,
    })
  }

  /// Send a message to a thread the caller reaches. Sending an identifier that this caller already stored in this thread returns that
  /// message and stores nothing.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach; an invalid-message-id error for an identifier that is not a UUIDv7;
  /// a clock error for a new identifier more than five minutes from the server's clock; an invalid relationship for a reply to a
  /// message that is not in the thread; an identifier-taken error when the identifier belongs to another message; or a database,
  /// encryption or serialization error.
  pub async fn send(&self, caller: &Identity, thread_id: &str, request: SendMessage) -> Result<Sent> {
    let client = self.pool.get().await?;
    let reach = self.reach(&client, caller, thread_id).await?;
    let id = MessageId::parse(&request.id)?;
    let reply_to = request.reply_to_message_id.as_deref().map(MessageId::parse).transpose()?;
    if let Some(earlier) = self.earlier(&client, &reach, thread_id, &id).await? {
      return Ok(Sent {
        message: earlier.into_wire()?,
        created: false,
      });
    }
    let now = u64::try_from(Timestamp::now().as_millisecond())?;
    if now.abs_diff(id.unix_millis()) > ID_CLOCK_WINDOW_MILLIS {
      return Err(Error::MessageIdClock);
    }

    let sealed = self
      .seal_blocks(&reach.space_id, &id.to_string(), thread_id, &request.blocks)
      .await?;
    let tokens = self.index.tokens(&reach.space_id, spoken(&request.blocks)).await?;
    let kinds: Vec<String> = request.blocks.iter().map(|block| block.kind().to_owned()).collect();
    let stored = InsertMessage::builder()
      .id(*id.as_uuid())
      .role(Role::User.as_str())
      .blocks(&sealed)
      .block_kinds(&kinds)
      .bot_id(None)
      .author_user_id(Some(reach.user_id.as_str()))
      .reply_to_message_id(reply_to.map(|id| *id.as_uuid()))
      .created_at(None)
      .search_tokens(&tokens.tokens)
      .analyzer_version(tokens.version)
      .thread_id(thread_id)
      .build()
      .query_opt(&client)
      .await?
      .is_some();
    // Read it back: it is the stored message, whether this request or a concurrent one with the same identifier stored it. None means
    // the reply names no message of this thread, so nothing was stored.
    let message = self
      .earlier(&client, &reach, thread_id, &id)
      .await?
      .ok_or(Error::InvalidRelationship)?;
    Ok(Sent {
      message: message.into_wire()?,
      created: stored,
    })
  }

  /// The message already stored under `id`, when it is this caller's in this thread; another message's identifier is taken.
  async fn earlier(&self, client: &impl GenericClient, reach: &Reach, thread_id: &str, id: &MessageId) -> Result<Option<Stored>> {
    let Some(row) = GetMessage::builder().id(*id.as_uuid()).build().query_opt(client).await? else {
      return Ok(None);
    };
    if row.thread_id != thread_id || row.author_user_id.as_deref() != Some(reach.user_id.as_str()) {
      return Err(Error::MessageIdTaken);
    }
    self.open(Joined::from(row), &reach.user_id).await.map(Some)
  }

  /// Delete a message of a thread the caller reaches: a bot's or the application's, or the caller's own.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach or a message that is not in it, a forbidden error for another
  /// person's message, or a database error.
  pub async fn delete_message(&self, caller: &Identity, thread_id: &str, message_id: &str) -> Result<()> {
    let client = self.pool.get().await?;
    let reach = self.reach(&client, caller, thread_id).await?;
    let id = MessageId::parse(message_id).ok().ok_or(Error::NotFound)?;
    let deleted = DeleteMessage::builder()
      .id(*id.as_uuid())
      .thread_id(thread_id)
      .user_id(Some(reach.user_id.as_str()))
      .build()
      .query_opt(&client)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match GetMessage::builder().id(*id.as_uuid()).build().query_opt(&client).await? {
      Some(row) if row.thread_id == thread_id => Err(Error::Forbidden),
      _ => Err(Error::NotFound),
    }
  }

  /// Delete, in one statement, every message of a thread the caller reaches that [`Self::delete_message`] lets them delete: their
  /// own and every bot's or the application's. Other people's messages stay.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach, or a database error.
  pub async fn clear(&self, caller: &Identity, thread_id: &str) -> Result<()> {
    let client = self.pool.get().await?;
    let reach = self.reach(&client, caller, thread_id).await?;
    ClearMessages::builder()
      .thread_id(thread_id)
      .user_id(Some(reach.user_id.as_str()))
      .build()
      .query_one(&client)
      .await?;
    Ok(())
  }

  /// Answer a bot's question with one of the actions it offers: the question records the answer. Answering again with the same action
  /// changes nothing; a question already answered otherwise keeps its answer.
  ///
  /// # Errors
  /// Returns not found for a thread the caller does not reach or a message that is not in it; not asked for a message with no question,
  /// or an action the question does not offer; already answered for a question answered with another action; or a database,
  /// encryption or serialization error.
  pub async fn answer(&self, caller: &Identity, thread_id: &str, message_id: &str, request: AnswerAsk) -> Result<ThreadMessage> {
    let client = self.pool.get().await?;
    let reach = self.reach(&client, caller, thread_id).await?;
    let id = MessageId::parse(message_id).ok().ok_or(Error::NotFound)?;
    let row = GetMessage::builder()
      .id(*id.as_uuid())
      .build()
      .query_opt(&client)
      .await?
      .filter(|row| row.thread_id == thread_id)
      .ok_or(Error::NotFound)?;
    let mut stored = self.open(Joined::from(row), &reach.user_id).await?;
    let question = stored
      .message
      .blocks
      .iter_mut()
      .find_map(|block| match block {
        MessageBlock::Ask(ask) => Some(ask),
        _ => None,
      })
      .ok_or(Error::NotAsked)?;
    if !question.actions.iter().any(|action| action.id == request.action_id) {
      return Err(Error::NotAsked);
    }
    match question.answer.as_deref() {
      Some(answer) if answer == request.action_id => return stored.into_wire(),
      Some(_) => return Err(Error::AlreadyAnswered),
      None => {}
    }
    question.status = Some(AskStatus::Answered);
    question.answer = Some(request.action_id);
    let sealed = self
      .seal_blocks(&reach.space_id, &id.to_string(), thread_id, &stored.message.blocks)
      .await?;
    UpdateMessageBlocks::builder()
      .blocks(&sealed)
      .id(*id.as_uuid())
      .thread_id(thread_id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    stored.into_wire()
  }
}

impl MessageState for TranscriptReader<'_> {
  type Error = Error;

  fn history(&self, thread: &ThreadId, page: Page) -> impl Stream<Item = Result<Message>> + Send {
    self.transcripts.rows(self.caller, thread, page).map_ok(|stored| stored.message)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, bot, say, share, sign_in, test_cipher};
  use deadpool_postgres::Client;
  use pairidaeza_cipher::Error as CipherError;
  use protocol::TextBlock;
  use test_context::test_context;
  use uuid::{NoContext, Timestamp as UuidTimestamp};

  fn text(words: &str) -> MessageBlock {
    MessageBlock::Text(TextBlock { text: words.into() })
  }

  fn request(id: String, words: &str, reply_to: Option<&str>) -> SendMessage {
    SendMessage {
      id,
      blocks: vec![text(words)],
      reply_to_message_id: reply_to.map(str::to_owned),
    }
  }

  async fn send_text(transcripts: &Transcripts, person: &Person, thread_id: &str, words: &str) -> ThreadMessage {
    let request = request(Uuid::now_v7().to_string(), words, None);
    transcripts.send(&person.identity, thread_id, request).await.expect("send").message
  }

  /// A UUIDv7 made `seconds` from now.
  fn made_in(seconds: i64) -> String {
    let unix = u64::try_from(Timestamp::now().as_second() + seconds).expect("a time after the epoch");
    Uuid::new_v7(UuidTimestamp::from_unix(NoContext, unix, 0)).to_string()
  }

  fn query(before: Option<&String>, limit: u32) -> MessagesQuery {
    MessagesQuery {
      before: before.cloned(),
      limit: Some(limit),
    }
  }

  fn ids(page: &MessagePage) -> Vec<&str> {
    page.messages.iter().map(|message| message.id.as_str()).collect()
  }

  async fn count(client: &Client, table: &str) -> i64 {
    client
      .query_one(format!("SELECT count(*) FROM {table}").as_str(), &[])
      .await
      .expect("count")
      .get(0)
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn pages_run_newest_first_and_stay_put_while_newer_messages_arrive(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let transcripts = &database.engine.transcripts;
    let mut sent = Vec::new();
    for number in 1..=7 {
      sent.push(send_text(transcripts, &ada, &thread, &format!("message {number}")).await.id);
    }

    let first = transcripts.page(&ada.identity, &thread, query(None, 3)).await.expect("first page");
    assert_eq!(ids(&first), [&sent[6], &sent[5], &sent[4]]);
    assert_eq!(
      first.next_cursor.as_ref(),
      Some(&sent[4]),
      "the cursor is the oldest message of the page"
    );
    assert_eq!(first.messages[0].blocks, [text("message 7")]);

    send_text(transcripts, &ada, &thread, "message 8").await;
    let second = transcripts
      .page(&ada.identity, &thread, query(first.next_cursor.as_ref(), 3))
      .await
      .expect("second page");
    assert_eq!(
      ids(&second),
      [&sent[3], &sent[2], &sent[1]],
      "a newer message does not move older pages"
    );
    let third = transcripts
      .page(&ada.identity, &thread, query(second.next_cursor.as_ref(), 3))
      .await
      .expect("third page");
    assert_eq!(ids(&third), [sent[0].as_str()]);
    assert!(third.next_cursor.is_none(), "the last page has no cursor");
    let everything = transcripts
      .page(&ada.identity, &thread, MessagesQuery::default())
      .await
      .expect("default page");
    assert_eq!((everything.messages.len(), everything.next_cursor), (8, None));

    let stored = database
      .pool
      .get()
      .await
      .expect("connection")
      .query_one(
        "SELECT blocks, block_kinds FROM messages WHERE id = $1",
        &[&Uuid::parse_str(&sent[0]).expect("uuid")],
      )
      .await
      .expect("stored message");
    let (blocks, kinds): (Vec<u8>, Vec<String>) = (stored.get(0), stored.get(1));
    assert!(
      blocks.first() == Some(&1) && !blocks.windows(9).any(|window| window == b"message 1"),
      "the blocks are sealed at rest: {blocks:?}"
    );
    assert_eq!(kinds, ["text"], "the kinds stay in plain text for filters");

    let history: Vec<Message> = transcripts
      .reader(&ada.identity)
      .history(&ThreadId::from(thread.clone()), Page { before: None, limit: 2 })
      .try_collect()
      .await
      .expect("history");
    assert_eq!(
      history.iter().map(|message| message.id.to_string()).collect::<Vec<_>>(),
      [everything.messages[0].id.clone(), everything.messages[1].id.clone()],
      "the run's history is the same stream, newest first"
    );
    assert_eq!(history[0].role, Role::User);
    assert_eq!(history[0].author_user_id.as_deref(), Some(ada.user_id.as_str()));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_reply_answers_a_message_of_its_own_thread_and_loses_its_preview_when_that_message_goes(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let first = bot(database, &ada, &ada.space_id, "First").await;
    let second = bot(database, &ada, &ada.space_id, "Second").await;
    let transcripts = &database.engine.transcripts;
    let parent = send_text(transcripts, &ada, &first, "What time is it?").await;

    let reply = transcripts
      .send(&ada.identity, &first, request(Uuid::now_v7().to_string(), "Noon", Some(&parent.id)))
      .await
      .expect("reply")
      .message;
    assert_eq!(reply.reply_to_message_id.as_deref(), Some(parent.id.as_str()));
    assert_eq!(
      reply.reply_preview,
      Some(ReplyPreview {
        role: MessageRole::User,
        bot_id: None,
        mine: true,
        author: Some(MessageAuthor {
          id: ada.user_id.clone(),
          name: "ada".into()
        }),
        text: "What time is it?".into(),
      })
    );

    for (why, target) in [("a message of another thread", parent.id.clone()), ("no such message", made_in(0))] {
      let refused = transcripts
        .send(&ada.identity, &second, request(Uuid::now_v7().to_string(), "Noon", Some(&target)))
        .await;
      assert!(matches!(refused, Err(Error::InvalidRelationship)), "{why}");
    }
    let none = transcripts
      .page(&ada.identity, &second, MessagesQuery::default())
      .await
      .expect("page");
    assert!(none.messages.is_empty(), "a refused reply stores nothing");

    transcripts
      .delete_message(&ada.identity, &first, &parent.id)
      .await
      .expect("delete the parent");
    let page = transcripts
      .page(&ada.identity, &first, MessagesQuery::default())
      .await
      .expect("page");
    assert_eq!(ids(&page), [&reply.id]);
    assert!(page.messages[0].reply_to_message_id.is_none() && page.messages[0].reply_preview.is_none());
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn another_spaces_thread_is_not_found_for_every_operation(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let message = say(database, &ada, &thread, "Private").await;
    let transcripts = &database.engine.transcripts;
    let stranger = &bob.identity;

    assert!(matches!(
      transcripts.page(stranger, &thread, MessagesQuery::default()).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts
        .send(stranger, &thread, request(Uuid::now_v7().to_string(), "Hi", None))
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts.delete_message(stranger, &thread, &message).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts.page(stranger, "missing", MessagesQuery::default()).await,
      Err(Error::NotFound)
    ));
    let history: Result<Vec<Message>> = transcripts
      .reader(stranger)
      .history(&ThreadId::from(thread.clone()), Page { before: None, limit: 10 })
      .try_collect()
      .await;
    assert!(matches!(history, Err(Error::NotFound)));
    let client = database.pool.get().await.expect("connection");
    assert_eq!(count(&client, "messages").await, 1, "nothing was stored or deleted");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_resent_identifier_stores_nothing_new_and_never_takes_another_messages(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let other = bot(database, &ada, &ada.space_id, "Other").await;
    let transcripts = &database.engine.transcripts;
    let client = database.pool.get().await.expect("connection");

    let id = Uuid::now_v7().to_string();
    let first = transcripts
      .send(&ada.identity, &thread, request(id.clone(), "Hello", None))
      .await
      .expect("send");
    let again = transcripts
      .send(&ada.identity, &thread, request(id.clone(), "Hello again", None))
      .await
      .expect("resend");
    assert_eq!((first.created, again.created), (true, false));
    assert_eq!(again.message, first.message, "the resend returns the stored message");
    assert_eq!(count(&client, "messages").await, 1);

    assert!(matches!(
      transcripts.send(&ada.identity, &other, request(id.clone(), "Hello", None)).await,
      Err(Error::MessageIdTaken)
    ));
    assert!(matches!(
      transcripts.send(&bob.identity, &thread, request(id, "Hello", None)).await,
      Err(Error::MessageIdTaken)
    ));
    assert_eq!(count(&client, "messages").await, 1);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn an_identifier_more_than_five_minutes_off_the_clock_is_refused(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let transcripts = &database.engine.transcripts;

    for (why, id) in [
      ("an hour old", made_in(-3600)),
      ("six minutes old", made_in(-360)),
      ("six minutes ahead", made_in(360)),
    ] {
      assert!(
        matches!(
          transcripts.send(&ada.identity, &thread, request(id, "Hi", None)).await,
          Err(Error::MessageIdClock)
        ),
        "{why}"
      );
    }
    for (why, id) in [
      ("a UUIDv4", "67e55044-10b1-426f-9247-bb680e5fe0c8".to_owned()),
      ("not a UUID", "message-1".to_owned()),
    ] {
      assert!(
        matches!(
          transcripts.send(&ada.identity, &thread, request(id, "Hi", None)).await,
          Err(Error::InvalidMessageId(_))
        ),
        "{why}"
      );
    }
    assert!(matches!(
      transcripts
        .page(&ada.identity, &thread, query(Some(&"message-1".to_owned()), 3))
        .await,
      Err(Error::InvalidMessageId(_))
    ));
    assert_eq!(count(&database.pool.get().await.expect("connection"), "messages").await, 0);
    for (why, id) in [("four minutes old", made_in(-240)), ("four minutes ahead", made_in(240))] {
      assert!(
        transcripts.send(&ada.identity, &thread, request(id, "Hi", None)).await.is_ok(),
        "{why}"
      );
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sealed_value_moved_to_another_row_fails_to_open(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let first = send_text(&database.engine.transcripts, &ada, &thread, "first").await.id;
    let second = send_text(&database.engine.transcripts, &ada, &thread, "second").await.id;

    let restarted = Transcripts::new(database.pool.clone(), test_cipher(&database.url).await, database.index.clone());
    let page = restarted
      .page(&ada.identity, &thread, MessagesQuery::default())
      .await
      .expect("a new process unwraps the stored key");
    assert_eq!(page.messages[1].blocks, [text("first")]);
    let client = database.pool.get().await.expect("connection");
    assert_eq!(count(&client, "kms_keyrings").await, 1, "one keyring for the space");

    let copied = client
      .execute(
        "UPDATE messages SET blocks = (SELECT blocks FROM messages WHERE id = $1) WHERE id = $2",
        &[&Uuid::parse_str(&first).expect("uuid"), &Uuid::parse_str(&second).expect("uuid")],
      )
      .await
      .expect("copy the sealed blocks");
    assert_eq!(copied, 1);
    assert!(matches!(
      restarted.page(&ada.identity, &thread, MessagesQuery::default()).await,
      Err(Error::Cipher(CipherError::Open { .. }))
    ));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_space_deletes_its_keyring_in_the_same_transaction(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let adas = bot(database, &ada, &ada.space_id, "Bot").await;
    let bobs = bot(database, &bob, &bob.space_id, "Bot").await;
    say(database, &ada, &adas, "gone").await;
    say(database, &bob, &bobs, "kept").await;
    let mut client = database.pool.get().await.expect("connection");
    assert_eq!(count(&client, "kms_keyrings").await, 2);

    let transaction = client.transaction().await.expect("transaction");
    transaction
      .execute("DELETE FROM spaces WHERE id = $1", &[&ada.space_id])
      .await
      .expect("delete the space");
    transaction.rollback().await.expect("roll back");
    assert_eq!(count(&client, "kms_keyrings").await, 2, "a rolled-back delete keeps the keyring");

    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&ada.space_id])
      .await
      .expect("delete the space");
    let left: Vec<String> = client
      .query("SELECT id FROM kms_keyrings", &[])
      .await
      .expect("keyrings")
      .iter()
      .map(|row| row.get(0))
      .collect();
    assert_eq!(left, [format!("space.{}", bob.space_id)]);
    let page = database
      .engine
      .transcripts
      .page(&bob.identity, &bobs, MessagesQuery::default())
      .await
      .expect("another space still opens");
    assert_eq!(page.messages[0].blocks, [text("kept")]);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn concurrent_first_messages_of_a_space_share_one_key(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let transcripts = &database.engine.transcripts;

    let (a, b) = tokio::join!(
      send_text(transcripts, &ada, &thread, "one"),
      send_text(transcripts, &ada, &thread, "two")
    );
    assert_eq!(count(&database.pool.get().await.expect("connection"), "kms_keyrings").await, 1);
    let page = transcripts
      .page(&ada.identity, &thread, MessagesQuery::default())
      .await
      .expect("page");
    assert_eq!(page.messages.len(), 2);
    assert!(ids(&page).contains(&a.id.as_str()) && ids(&page).contains(&b.id.as_str()));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_person_deletes_only_their_own_messages_but_anyone_may_delete_a_bots(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let message = say(database, &ada, &thread, "Mine").await;
    let transcripts = &database.engine.transcripts;

    assert!(matches!(
      transcripts.delete_message(&bob.identity, &thread, &message).await,
      Err(Error::Forbidden)
    ));
    assert!(matches!(
      transcripts.delete_message(&bob.identity, &thread, &made_in(0)).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts.delete_message(&bob.identity, &thread, "message-1").await,
      Err(Error::NotFound)
    ));
    let by_a_bot = Uuid::now_v7();
    let client = database.pool.get().await.expect("connection");
    client
      .execute(
        "INSERT INTO messages (id, organization_id, space_id, thread_id, role, blocks, block_kinds, bot_id)
         VALUES ($1, $2, $3, $4, 'bot', 'sealed elsewhere', ARRAY['text'], $4)",
        &[&by_a_bot, &ada.organization_id, &ada.space_id, &thread],
      )
      .await
      .expect("a bot's message");
    transcripts
      .delete_message(&bob.identity, &thread, &by_a_bot.to_string())
      .await
      .expect("anyone may delete a bot's message");
    transcripts
      .delete_message(&ada.identity, &thread, &message)
      .await
      .expect("the author deletes");
    assert_eq!(count(&client, "messages").await, 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn the_server_marks_which_messages_are_the_callers(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let transcripts = &database.engine.transcripts;

    let from_ada = transcripts
      .send(&ada.identity, &thread, request(Uuid::now_v7().to_string(), "Hello", None))
      .await
      .expect("ada sends");
    assert!(from_ada.message.mine, "a sent message is the sender's");
    let from_bob = transcripts
      .send(
        &bob.identity,
        &thread,
        request(Uuid::now_v7().to_string(), "Hi", Some(&from_ada.message.id)),
      )
      .await
      .expect("bob replies")
      .message;
    assert!(from_bob.mine);
    assert_eq!(
      from_bob.reply_preview.map(|preview| preview.mine),
      Some(false),
      "ada wrote what bob answers"
    );
    let resent = transcripts
      .send(&bob.identity, &thread, request(from_bob.id.clone(), "Hi", None))
      .await
      .expect("bob resends")
      .message;
    assert!(resent.mine, "a resend answers for the caller too");

    // The same page, read by each member: the flag follows the reader, not the message.
    for (reader, person, mine_ids) in [("ada", &ada, [from_ada.message.id.as_str()]), ("bob", &bob, [from_bob.id.as_str()])] {
      let page = transcripts
        .page(&person.identity, &thread, MessagesQuery::default())
        .await
        .expect("page");
      let flagged: Vec<&str> = page
        .messages
        .iter()
        .filter(|message| message.mine)
        .map(|message| message.id.as_str())
        .collect();
      assert_eq!(flagged, mine_ids, "{reader} sees only their own message as theirs");
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn clearing_removes_the_callers_and_the_bots_messages_and_leaves_other_members(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let other = bot(database, &ada, &ada.space_id, "Other").await;
    let transcripts = &database.engine.transcripts;
    send_text(transcripts, &ada, &thread, "one").await;
    send_text(transcripts, &ada, &thread, "two").await;
    let kept = send_text(transcripts, &bob, &thread, "Bob's").await;
    let elsewhere = send_text(transcripts, &ada, &other, "Another chat").await;
    let client = database.pool.get().await.expect("connection");
    for role in ["bot", "system"] {
      client
        .execute(
          "INSERT INTO messages (id, organization_id, space_id, thread_id, role, blocks, block_kinds, bot_id)
           VALUES ($1, $2, $3, $4, $5, 'sealed elsewhere', ARRAY['text'], $4)",
          &[&Uuid::now_v7(), &ada.organization_id, &ada.space_id, &thread, &role],
        )
        .await
        .expect("a bot's or the application's message");
    }

    transcripts.clear(&ada.identity, &thread).await.expect("clear");
    let page = transcripts
      .page(&ada.identity, &thread, MessagesQuery::default())
      .await
      .expect("page");
    assert_eq!(ids(&page), [kept.id.as_str()], "only the other member's message is left");
    assert_eq!(count(&client, "messages").await, 2, "another chat is untouched");
    assert_eq!(
      ids(
        &transcripts
          .page(&ada.identity, &other, MessagesQuery::default())
          .await
          .expect("page")
      ),
      [elsewhere.id.as_str()]
    );
    transcripts.clear(&ada.identity, &thread).await.expect("clearing again is fine");

    let eve = sign_in(database, "eve").await;
    assert!(matches!(transcripts.clear(&eve.identity, &thread).await, Err(Error::NotFound)));
    assert_eq!(count(&client, "messages").await, 2, "another space's thread is not cleared");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_chats_preview_is_its_latest_message_with_words(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let talked = bot(database, &ada, &ada.space_id, "Talked").await;
    let quiet = bot(database, &ada, &ada.space_id, "Quiet").await;
    let transcripts = &database.engine.transcripts;
    send_text(transcripts, &ada, &talked, "first").await;
    let latest = send_text(transcripts, &ada, &talked, "  second\n   line ").await;
    let earlier = send_text(transcripts, &ada, &quiet, &"x".repeat(300)).await;

    let chats = transcripts.chats(&ada.identity).await.expect("chats");
    let chat = |id: &str| chats.iter().find(|chat| chat.id == id).expect("chat");
    assert_eq!(
      (chat(&talked).preview.as_str(), chat(&talked).time.as_str()),
      ("second line", latest.created_at.as_str())
    );
    assert_eq!(chat(&quiet).preview.chars().count(), CHAT_PREVIEW_CHARS);
    assert!(chat(&quiet).preview.ends_with('…'));
    assert_eq!(chat(&quiet).time, earlier.created_at);
    let default = chats
      .iter()
      .find(|chat| chat.id != talked && chat.id != quiet)
      .expect("the default bot's chat");
    assert_eq!(
      (default.preview.as_str(), default.time.as_str()),
      ("", ""),
      "a chat without messages has no preview"
    );
  }
}
