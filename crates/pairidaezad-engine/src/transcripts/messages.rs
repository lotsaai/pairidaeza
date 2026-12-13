//! Messages: a thread's transcript, sealed at rest under its space's data key and indexed for search.

use std::time::Duration;

use bot_runtime::MessageId;
use jiff::Timestamp;
use pairidaeza_search::ANALYZER_VERSION;
use pairidaezad_storage::{
  GetMessage, GetThreadOwner, InsertMessage, ListSealedMessages, ListUnindexedMessages, ResealMessageBlocks, UpdateMessageSearchTokens,
};
use protocol::{MessageBlock, MessageRole};
use serde::Deserialize;
use uuid::Uuid;

use super::Transcripts;
use crate::{
  Error, Result,
  host::{MessageRow, SealedBlocks, SealedTools, Spoken, role_text},
  ids::Named,
};

/// How many characters a chat's preview keeps.
pub(crate) const CHAT_PREVIEW_CHARS: usize = 120;

/// How many messages one page of resealing or re-indexing reads.
const PAGE: i64 = 500;

/// The first words a message says, on one line, cut to `max` characters.
pub(crate) fn snippet(blocks: &[MessageBlock], max: usize) -> String {
  let words = blocks.iter().find_map(MessageBlock::spoken).unwrap_or_default();
  let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
  if line.chars().count() <= max {
    return line;
  }
  let mut cut: String = line.chars().take(max.saturating_sub(1)).collect();
  cut.push('…');
  cut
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

/// A message an account import brings into a thread it made, under a new identifier, with the time it was first written.
#[derive(Debug, Clone)]
pub(crate) struct RestoredMessage {
  /// Its new UUIDv7 identifier.
  pub(crate) id: Uuid,
  /// The space of its thread.
  pub(crate) space_id: Uuid,
  /// The thread it belongs to.
  pub(crate) thread_id: Uuid,
  /// Who wrote it.
  pub(crate) role: MessageRole,
  /// The bot that wrote it, for a bot's message.
  pub(crate) bot_id: Option<Uuid>,
  /// The person that wrote it, for a person's message: the one importing.
  pub(crate) author_user_id: Option<Uuid>,
  /// What it says.
  pub(crate) blocks: Vec<MessageBlock>,
  /// The message of the same thread it answers, already restored.
  pub(crate) reply_to_message_id: Option<Uuid>,
  /// When it was first written.
  pub(crate) created_at: Timestamp,
}

impl Transcripts {
  /// The blocks a message's sealed bytes hold, read from the message `id` of `thread_id` in `space_id`.
  pub(super) async fn open_blocks(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, sealed: Vec<u8>) -> Result<Vec<MessageBlock>> {
    let row = MessageRow::new(space_id, id, thread_id);
    let blocks: SealedBlocks = self.cipher.open(&row.blocks(), sealed).await?;
    Ok(blocks.0)
  }

  /// `blocks` sealed under the active key version of `space_id` for the message `id` of `thread_id`.
  async fn seal_blocks(&self, space_id: Uuid, id: Uuid, thread_id: Uuid, blocks: &[MessageBlock]) -> Result<Vec<u8>> {
    let plain = SealedBlocks::new(blocks.to_vec());
    Ok(self.cipher.seal(&MessageRow::new(space_id, id, thread_id).blocks(), &plain).await?)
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
      let thread_id: Uuid = message.thread_id.named()?;
      let bot_id: Option<Uuid> = message.bot_id.as_deref().map(Named::named).transpose()?;
      let owner = GetThreadOwner::builder()
        .id(thread_id)
        .build()
        .query_opt(&client)
        .await?
        .ok_or(Error::NotFound)?;
      let user_id = owner.user_id.ok_or(Error::NotFound)?;
      let id = MessageId::parse(&message.id)?;
      let reply_to = message.reply_to_message_id.as_deref().map(MessageId::parse).transpose()?;
      let written = Timestamp::now().checked_sub(Duration::from_secs(u64::from(message.minutes_ago).saturating_mul(60)))?;
      let sealed = self.seal_blocks(owner.space_id, *id.as_ref(), thread_id, &message.blocks).await?;
      let tokens = self.index.tokens(owner.space_id, Spoken::from(message.blocks.as_slice()).0).await?;
      let kinds: Vec<String> = message.blocks.iter().map(|block| block.kind().to_owned()).collect();
      let role = message.role;
      InsertMessage::builder()
        .id(*id.as_ref())
        .role(role_text(role))
        .blocks(&sealed)
        .block_kinds(&kinds)
        .bot_id(bot_id)
        .author_user_id((role == MessageRole::User).then_some(user_id))
        .reply_to_message_id(reply_to.map(|id| *id.as_ref()))
        .created_at(Some(&written))
        .run_id(None)
        .tool_history(None)
        .partial(false)
        .search_tokens(&tokens.tokens)
        .analyzer_version(tokens.version)
        .thread_id(thread_id)
        .build()
        .query_opt(&client)
        .await?;
      if GetMessage::builder().id(*id.as_ref()).build().query_opt(&client).await?.is_none() {
        return Err(Error::InvalidRelationship);
      }
    }
    Ok(())
  }

  /// Store a message an account import brings, sealed and indexed like a sent one.
  ///
  /// # Errors
  /// Returns an invalid relationship when the thread is gone or the reply names no message of it, or a database, encryption or
  /// analysis error.
  pub(crate) async fn restore(&self, message: &RestoredMessage) -> Result<()> {
    let client = self.pool.get().await?;
    let sealed = self
      .seal_blocks(message.space_id, message.id, message.thread_id, &message.blocks)
      .await?;
    let tokens = self
      .index
      .tokens(message.space_id, Spoken::from(message.blocks.as_slice()).0)
      .await?;
    let kinds: Vec<String> = message.blocks.iter().map(|block| block.kind().to_owned()).collect();
    InsertMessage::builder()
      .id(message.id)
      .role(role_text(message.role))
      .blocks(&sealed)
      .block_kinds(&kinds)
      .bot_id(message.bot_id)
      .author_user_id(message.author_user_id)
      .reply_to_message_id(message.reply_to_message_id)
      .created_at(Some(&message.created_at))
      .run_id(None)
      .tool_history(None)
      .partial(false)
      .search_tokens(&tokens.tokens)
      .analyzer_version(tokens.version)
      .thread_id(message.thread_id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::InvalidRelationship)?;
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
        let sealed_at = MessageRow::new(row.space_id, row.id, row.thread_id);
        let blocks = self.cipher.reseal::<SealedBlocks>(&sealed_at.blocks(), row.blocks.clone()).await?;
        let tools = match &row.tool_history {
          Some(sealed) => self.cipher.reseal::<SealedTools>(&sealed_at.tools(), sealed.clone()).await?,
          None => None,
        };
        if blocks.is_none() && tools.is_none() {
          continue;
        }
        let tool_history = tools.or_else(|| row.tool_history.clone());
        // A message changed since it was read was sealed by its writer under the active version already.
        let replaced = ResealMessageBlocks::builder()
          .blocks(blocks.as_ref().unwrap_or(&row.blocks))
          .tool_history(tool_history.as_deref())
          .id(row.id)
          .previous(&row.blocks)
          .previous_tool_history(row.tool_history.as_deref())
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
        let blocks = self.open_blocks(row.space_id, row.id, row.thread_id, row.blocks.clone()).await?;
        let tokens = self.index.tokens(row.space_id, Spoken::from(blocks.as_slice()).0).await?;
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
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, bot, say, share, sign_in_with_model as sign_in, test_cipher, uuid};
  use deadpool_postgres::Client;
  use pairidaeza_cipher::Error as CipherError;
  use protocol::{MessageAuthor, MessagePage, MessagesQuery, ReplyPreview, SendMessage, TextBlock, ThreadMessage};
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

  async fn send_text(database: &Database, person: &Person, thread_id: &str, words: &str) -> ThreadMessage {
    let request = request(Uuid::now_v7().to_string(), words, None);
    database
      .engine
      .send(&person.identity, thread_id, request)
      .await
      .expect("send")
      .message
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

  /// The spaces' keyrings, leaving out the people's, which seal their model credentials.
  const SPACE_KEYRINGS: &str = "kms_keyrings WHERE id LIKE 'space.%'";

  #[test_context(Database)]
  #[tokio::test]
  async fn pages_run_newest_first_and_stay_put_while_newer_messages_arrive(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let mut sent = Vec::new();
    for number in 1..=7 {
      sent.push(send_text(database, &ada, &thread, &format!("message {number}")).await.id);
    }

    let first = database
      .engine
      .page(&ada.identity, &thread, query(None, 3))
      .await
      .expect("first page");
    assert_eq!(ids(&first), [&sent[6], &sent[5], &sent[4]]);
    assert_eq!(
      first.next_cursor.as_ref(),
      Some(&sent[4]),
      "the cursor is the oldest message of the page"
    );
    assert_eq!(first.messages[0].blocks, [text("message 7")]);

    send_text(database, &ada, &thread, "message 8").await;
    let second = database
      .engine
      .page(&ada.identity, &thread, query(first.next_cursor.as_ref(), 3))
      .await
      .expect("second page");
    assert_eq!(
      ids(&second),
      [&sent[3], &sent[2], &sent[1]],
      "a newer message does not move older pages"
    );
    let third = database
      .engine
      .page(&ada.identity, &thread, query(second.next_cursor.as_ref(), 3))
      .await
      .expect("third page");
    assert_eq!(ids(&third), [sent[0].as_str()]);
    assert!(third.next_cursor.is_none(), "the last page has no cursor");
    let everything = database
      .engine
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
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_reply_answers_a_message_of_its_own_thread_and_loses_its_preview_when_that_message_goes(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let first = bot(database, &ada, &ada.space_id, "First").await;
    let second = bot(database, &ada, &ada.space_id, "Second").await;
    let parent = send_text(database, &ada, &first, "What time is it?").await;

    let reply = database
      .engine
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
      let refused = database
        .engine
        .send(&ada.identity, &second, request(Uuid::now_v7().to_string(), "Noon", Some(&target)))
        .await;
      assert!(matches!(refused, Err(Error::InvalidRelationship)), "{why}");
    }
    let none = database
      .engine
      .page(&ada.identity, &second, MessagesQuery::default())
      .await
      .expect("page");
    assert!(none.messages.is_empty(), "a refused reply stores nothing");

    database
      .engine
      .delete_message(&ada.identity, &first, &parent.id)
      .await
      .expect("delete the parent");
    let page = database
      .engine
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
    let transcripts = &database.engine;
    let stranger = &bob.identity;

    assert!(matches!(
      transcripts.page(stranger, &thread, MessagesQuery::default()).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      database
        .engine
        .send(stranger, &thread, request(Uuid::now_v7().to_string(), "Hi", None))
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts.delete_message(stranger, &thread, &message).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      transcripts
        .page(stranger, &Uuid::now_v7().to_string(), MessagesQuery::default())
        .await,
      Err(Error::NotFound)
    ));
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
    let client = database.pool.get().await.expect("connection");

    let id = Uuid::now_v7().to_string();
    let first = database
      .engine
      .send(&ada.identity, &thread, request(id.clone(), "Hello", None))
      .await
      .expect("send");
    let again = database
      .engine
      .send(&ada.identity, &thread, request(id.clone(), "Hello again", None))
      .await
      .expect("resend");
    assert_eq!((first.created, again.created), (true, false));
    assert_eq!(again.message, first.message, "the resend returns the stored message");
    assert_eq!(count(&client, "messages").await, 1);

    assert!(matches!(
      database
        .engine
        .send(&ada.identity, &other, request(id.clone(), "Hello", None))
        .await,
      Err(Error::MessageIdTaken)
    ));
    assert!(matches!(
      database.engine.send(&bob.identity, &thread, request(id, "Hello", None)).await,
      Err(Error::MessageIdTaken)
    ));
    assert_eq!(count(&client, "messages").await, 1);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn an_identifier_more_than_five_minutes_off_the_clock_is_refused(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let transcripts = &database.engine;

    for (why, id) in [
      ("an hour old", made_in(-3600)),
      ("six minutes old", made_in(-360)),
      ("six minutes ahead", made_in(360)),
    ] {
      assert!(
        matches!(
          database.engine.send(&ada.identity, &thread, request(id, "Hi", None)).await,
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
          database.engine.send(&ada.identity, &thread, request(id, "Hi", None)).await,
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
        database.engine.send(&ada.identity, &thread, request(id, "Hi", None)).await.is_ok(),
        "{why}"
      );
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sealed_value_moved_to_another_row_fails_to_open(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let first = send_text(database, &ada, &thread, "first").await.id;
    let second = send_text(database, &ada, &thread, "second").await.id;

    let restarted = database.engine_with(test_cipher(&database.url).await);
    let page = restarted
      .page(&ada.identity, &thread, MessagesQuery::default())
      .await
      .expect("a new process unwraps the stored key");
    assert_eq!(page.messages[1].blocks, [text("first")]);
    let client = database.pool.get().await.expect("connection");
    assert_eq!(count(&client, SPACE_KEYRINGS).await, 1, "one keyring for the space");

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
    assert_eq!(count(&client, SPACE_KEYRINGS).await, 2);

    let transaction = client.transaction().await.expect("transaction");
    transaction
      .execute("DELETE FROM spaces WHERE id = $1", &[&uuid(&ada.space_id)])
      .await
      .expect("delete the space");
    transaction.rollback().await.expect("roll back");
    assert_eq!(count(&client, SPACE_KEYRINGS).await, 2, "a rolled-back delete keeps the keyring");

    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&uuid(&ada.space_id)])
      .await
      .expect("delete the space");
    let left: Vec<String> = client
      .query(format!("SELECT id FROM {SPACE_KEYRINGS}").as_str(), &[])
      .await
      .expect("keyrings")
      .iter()
      .map(|row| row.get(0))
      .collect();
    assert_eq!(left, [format!("space.{}", bob.space_id)]);
    let page = database
      .engine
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

    let (a, b) = tokio::join!(send_text(database, &ada, &thread, "one"), send_text(database, &ada, &thread, "two"));
    assert_eq!(count(&database.pool.get().await.expect("connection"), SPACE_KEYRINGS).await, 1);
    let page = database
      .engine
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
    let transcripts = &database.engine;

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
        &[&by_a_bot, &uuid(&ada.organization_id), &uuid(&ada.space_id), &uuid(&thread)],
      )
      .await
      .expect("a bot's message");
    database
      .engine
      .delete_message(&bob.identity, &thread, &by_a_bot.to_string())
      .await
      .expect("anyone may delete a bot's message");
    database
      .engine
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

    let from_ada = database
      .engine
      .send(&ada.identity, &thread, request(Uuid::now_v7().to_string(), "Hello", None))
      .await
      .expect("ada sends");
    assert!(from_ada.message.mine, "a sent message is the sender's");
    let from_bob = database
      .engine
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
    let resent = database
      .engine
      .send(&bob.identity, &thread, request(from_bob.id.clone(), "Hi", None))
      .await
      .expect("bob resends")
      .message;
    assert!(resent.mine, "a resend answers for the caller too");

    // The same page, read by each member: the flag follows the reader, not the message.
    for (reader, person, mine_ids) in [("ada", &ada, [from_ada.message.id.as_str()]), ("bob", &bob, [from_bob.id.as_str()])] {
      let page = database
        .engine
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
    let transcripts = &database.engine;
    send_text(database, &ada, &thread, "one").await;
    send_text(database, &ada, &thread, "two").await;
    let kept = send_text(database, &bob, &thread, "Bob's").await;
    let elsewhere = send_text(database, &ada, &other, "Another chat").await;
    let client = database.pool.get().await.expect("connection");
    for role in ["bot", "system"] {
      client
        .execute(
          "INSERT INTO messages (id, organization_id, space_id, thread_id, role, blocks, block_kinds, bot_id)
           VALUES ($1, $2, $3, $4, $5, 'sealed elsewhere', ARRAY['text'], $4)",
          &[
            &Uuid::now_v7(),
            &uuid(&ada.organization_id),
            &uuid(&ada.space_id),
            &uuid(&thread),
            &role,
          ],
        )
        .await
        .expect("a bot's or the application's message");
    }

    database.engine.clear(&ada.identity, &thread).await.expect("clear");
    let page = database
      .engine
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
    database.engine.clear(&ada.identity, &thread).await.expect("clearing again is fine");

    let eve = sign_in(database, "eve").await;
    assert!(matches!(database.engine.clear(&eve.identity, &thread).await, Err(Error::NotFound)));
    assert_eq!(count(&client, "messages").await, 2, "another space's thread is not cleared");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_chats_preview_is_its_latest_message_with_words(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let talked = bot(database, &ada, &ada.space_id, "Talked").await;
    let quiet = bot(database, &ada, &ada.space_id, "Quiet").await;
    let transcripts = &database.engine.transcripts;
    send_text(database, &ada, &talked, "first").await;
    let latest = send_text(database, &ada, &talked, "  second\n   line ").await;
    let earlier = send_text(database, &ada, &quiet, &"x".repeat(300)).await;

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
