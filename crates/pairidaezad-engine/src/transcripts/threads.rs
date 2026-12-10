//! Threads: a bot's own conversation and group conversations, each person's sections, and each person's own state of a thread.

use std::{collections::HashMap, time::SystemTime};

use bot_runtime::{BotId, ConversationState, MessageId, Thread, ThreadId, ThreadKind};
use deadpool_postgres::{GenericClient, Transaction};
use jiff::Timestamp;
use pairidaezad_storage::{
  DeleteGroup, DeleteSection, DissolveSmallGroups, GetThread, GetThreadRow, InsertBotThread, InsertGroup, InsertGroupBot, InsertGroupBots,
  InsertSection, ListChats, ListGroupBotIds, ListGroupBots, ListSections, LockGroup, RenameSection as RenameSectionQuery,
  SetThreadPositions, UpsertThreadState,
};
use protocol::{BotDefinition, Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
use uuid::Uuid;

use super::{TranscriptReader, Transcripts};
use crate::{Error, Identity, Result};

fn millis(time: SystemTime) -> Result<u64> {
  Ok(u64::try_from(Timestamp::try_from(time)?.as_millisecond())?)
}

fn system_time(millis: u64) -> Result<SystemTime> {
  Ok(SystemTime::from(Timestamp::from_millisecond(i64::try_from(millis)?)?))
}

impl ConversationState for TranscriptReader<'_> {
  type Error = Error;

  async fn thread(&self, id: &ThreadId) -> Result<Option<Thread>> {
    let client = self.transcripts.pool.get().await?;
    let Some(row) = self.transcripts.thread(&client, self.caller, id.as_ref()).await? else {
      return Ok(None);
    };
    let kind = match (row.bot_id, row.name) {
      (Some(bot_id), _) => ThreadKind::Direct(BotId::from(bot_id)),
      (None, Some(name)) => ThreadKind::Group {
        name,
        bots: ListGroupBotIds::builder()
          .thread_id(&row.id)
          .build()
          .query_many(&client)
          .await?
          .into_iter()
          .map(|member| BotId::from(member.bot_id))
          .collect(),
      },
      (None, None) => return Err(Error::UntitledThread { id: row.id }),
    };
    Ok(Some(Thread {
      id: ThreadId::from(row.id),
      kind,
    }))
  }
}

impl Transcripts {
  /// Starts, in `transaction`, a bot's own conversation, which has the bot's id.
  pub(crate) async fn open_direct(&self, transaction: &Transaction<'_>, organization_id: &str, space_id: &str, bot_id: &str) -> Result<()> {
    InsertBotThread::builder()
      .id(bot_id)
      .organization_id(organization_id)
      .space_id(space_id)
      .bot_id(Some(bot_id))
      .build()
      .query_one(transaction)
      .await?;
    Ok(())
  }

  /// Dissolves, in `transaction`, the groups of a space that hold fewer than two bots, as a bot deletion leaves them.
  pub(crate) async fn dissolve_small_groups(&self, transaction: &Transaction<'_>, space_id: &str) -> Result<()> {
    DissolveSmallGroups::builder()
      .space_id(space_id)
      .build()
      .query_many(transaction)
      .await?;
    Ok(())
  }

  /// The caller's chats in their sidebar order: reordered chats by position, after the ones never reordered, newest first.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn chats(&self, caller: &Identity) -> Result<Vec<Chat>> {
    self.chats_with(&self.pool.get().await?, caller).await
  }

  async fn chats_with(&self, client: &impl GenericClient, caller: &Identity) -> Result<Vec<Chat>> {
    let mut groups: HashMap<String, Vec<BotId>> = HashMap::new();
    for row in ListGroupBots::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(client)
      .await?
    {
      groups.entry(row.thread_id).or_default().push(BotId::from(row.bot_id));
    }
    let rows = ListChats::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(client)
      .await?;
    let thread_ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let mut previews = self.previews(client, &thread_ids).await?;
    rows
      .into_iter()
      .map(|row| {
        let (preview, time) = previews
          .remove(&row.id)
          .map_or_else(Default::default, |latest| (latest.text, latest.time));
        let (kind, title) = match (row.bot_id, row.name) {
          (Some(bot_id), _) => {
            let bot = row
              .bot_definition
              .map(serde_json::from_value::<BotDefinition>)
              .transpose()?
              .ok_or_else(|| Error::UntitledThread { id: row.id.clone() })?;
            (ThreadKind::Direct(BotId::from(bot_id)), bot.name)
          }
          (None, Some(name)) => {
            let bots = groups.remove(&row.id).unwrap_or_default();
            (ThreadKind::Group { name: name.clone(), bots }, name)
          }
          (None, None) => return Err(Error::UntitledThread { id: row.id }),
        };
        let thread = Thread {
          id: ThreadId::from(row.id),
          kind,
        };
        Ok(Chat {
          bot_ids: thread.participants().iter().map(|bot| bot.as_ref().to_owned()).collect(),
          id: thread.id.into_string(),
          title,
          preview,
          time,
          space_id: row.space_id,
          pinned: row.pinned,
          unread: row.unread,
          archived: row.archived,
          section_id: row.section_id,
          snoozed_until: row.snoozed_until.map(millis).transpose()?,
          unread_marker: row.unread_marker.map(|id| id.to_string()),
        })
      })
      .collect()
  }

  async fn chat(&self, client: &impl GenericClient, caller: &Identity, id: &str) -> Result<Chat> {
    self
      .chats_with(client, caller)
      .await?
      .into_iter()
      .find(|chat| chat.id == id)
      .ok_or(Error::NotFound)
  }

  /// Create a group chat of bots of one space the caller belongs to; it starts at the top of their list.
  ///
  /// # Errors
  /// Returns not found for a space the caller is not in, an invalid relationship for a bot of another space, or a database error.
  pub async fn create_group(&self, caller: &Identity, request: CreateGroup) -> Result<Chat> {
    let id = Uuid::now_v7().to_string();
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    InsertGroup::builder()
      .id(&id)
      .name(Some(request.name.as_str()))
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(&request.space_id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let added = InsertGroupBots::builder()
      .bot_ids(&request.bot_ids)
      .thread_id(&id)
      .build()
      .query_many(&transaction)
      .await?;
    if added.len() != request.bot_ids.len() {
      return Err(Error::InvalidRelationship);
    }
    transaction.commit().await?;
    self.chat(&client, caller, &id).await
  }

  /// Add a bot of the group's space to a group chat; a bot already in it changes nothing.
  ///
  /// # Errors
  /// Returns not found, an invalid relationship for a full group or a bot of another space, or a database error.
  pub async fn join_group(&self, caller: &Identity, id: &str, request: JoinGroup) -> Result<Chat> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    LockGroup::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let members = ListGroupBotIds::builder().thread_id(id).build().query_many(&transaction).await?;
    if !members.iter().any(|member| member.bot_id == request.bot_id) {
      if u64::try_from(members.len())? >= GROUP_BOTS_MAX {
        return Err(Error::InvalidRelationship);
      }
      InsertGroupBot::builder()
        .bot_id(&request.bot_id)
        .thread_id(id)
        .build()
        .query_opt(&transaction)
        .await?
        .ok_or(Error::InvalidRelationship)?;
    }
    transaction.commit().await?;
    self.chat(&client, caller, id).await
  }

  /// Delete a group chat the caller reaches.
  ///
  /// # Errors
  /// Returns not found, a bot-thread error for a bot's own chat (deleted with the bot), or a database error.
  pub async fn delete_group(&self, caller: &Identity, id: &str) -> Result<()> {
    let client = self.pool.get().await?;
    let deleted = DeleteGroup::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&client)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match self.thread(&client, caller, id).await? {
      Some(_) => Err(Error::BotThread),
      None => Err(Error::NotFound),
    }
  }

  /// The thread `id`, when the caller reaches it through membership of its space.
  pub(crate) async fn thread(&self, client: &impl GenericClient, caller: &Identity, id: &str) -> Result<Option<GetThreadRow>> {
    Ok(
      GetThread::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .id(id)
        .build()
        .query_opt(client)
        .await?,
    )
  }

  /// Change the supplied fields of the caller's chat state; section and marker must belong to the caller and chat.
  ///
  /// # Errors
  /// Returns not found, an invalid-message-id error for a marker that is not a UUIDv7, an invalid relationship for a section that is
  /// not the caller's in the chat's space or a marker that is not a message of the chat, or a database error.
  pub async fn set_state(&self, caller: &Identity, id: &str, state: ChatState) -> Result<()> {
    let snoozed_until = state.snoozed_until.flatten().map(system_time).transpose()?;
    let unread_marker = state
      .unread_marker
      .as_ref()
      .and_then(Option::as_deref)
      .map(MessageId::parse)
      .transpose()?;
    let client = self.pool.get().await?;
    let saved = UpsertThreadState::builder()
      .pinned(state.pinned)
      .archived(state.archived)
      .unread(state.unread)
      .unread_marker(unread_marker.map(|marker| *marker.as_ref()))
      .snoozed_until(snoozed_until.as_ref())
      .section_id(state.section_id.as_ref().and_then(Option::as_deref))
      .set_unread_marker(state.unread_marker.is_some())
      .set_snoozed_until(state.snoozed_until.is_some())
      .set_section_id(state.section_id.is_some())
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&client)
      .await?;
    if saved.is_some() {
      return Ok(());
    }
    match self.thread(&client, caller, id).await? {
      Some(_) => Err(Error::InvalidRelationship),
      None => Err(Error::NotFound),
    }
  }

  /// Give each listed chat the position of its place in the list; every chat must be one the caller reaches.
  ///
  /// # Errors
  /// Returns not found when a listed chat is not the caller's, or a database error.
  pub async fn reorder(&self, caller: &Identity, order: ChatOrder) -> Result<()> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let placed = SetThreadPositions::builder()
      .chat_ids(&order.chat_ids)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&transaction)
      .await?;
    if placed.len() != order.chat_ids.len() {
      return Err(Error::NotFound);
    }
    transaction.commit().await?;
    Ok(())
  }

  /// The caller's sections, oldest first.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn sections(&self, caller: &Identity) -> Result<Vec<Section>> {
    let rows = ListSections::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&self.pool.get().await?)
      .await?;
    Ok(
      rows
        .into_iter()
        .map(|row| Section {
          id: row.id,
          space_id: row.space_id,
          name: row.name,
        })
        .collect(),
    )
  }

  /// Create a section in a space the caller belongs to.
  ///
  /// # Errors
  /// Returns not found for a space the caller is not in, or a database error.
  pub async fn create_section(&self, caller: &Identity, request: CreateSection) -> Result<Section> {
    let row = InsertSection::builder()
      .id(&Uuid::now_v7().to_string())
      .name(&request.name)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(&request.space_id)
      .build()
      .query_opt(&self.pool.get().await?)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(Section {
      id: row.id,
      space_id: row.space_id,
      name: row.name,
    })
  }

  /// Rename one of the caller's sections.
  ///
  /// # Errors
  /// Returns not found or a database error.
  pub async fn rename_section(&self, caller: &Identity, id: &str, request: RenameSection) -> Result<Section> {
    let row = RenameSectionQuery::builder()
      .name(&request.name)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&self.pool.get().await?)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(Section {
      id: row.id,
      space_id: row.space_id,
      name: row.name,
    })
  }

  /// Delete one of the caller's sections; its chats return to the plain list.
  ///
  /// # Errors
  /// Returns not found or a database error.
  pub async fn delete_section(&self, caller: &Identity, id: &str) -> Result<()> {
    DeleteSection::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&self.pool.get().await?)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, bot, say, share, sign_in};
  use protocol::Create;
  use std::slice::from_ref;
  use test_context::test_context;

  fn group(space_id: &str, name: &str, bot_ids: &[&String]) -> CreateGroup {
    CreateGroup {
      space_id: space_id.into(),
      name: name.into(),
      bot_ids: bot_ids.iter().map(|id| (*id).clone()).collect(),
    }
  }

  fn state() -> ChatState {
    ChatState::default()
  }

  async fn chats(database: &Database, person: &Person) -> Vec<Chat> {
    database.engine.transcripts.chats(&person.identity).await.expect("chats")
  }

  async fn chat(database: &Database, person: &Person, id: &str) -> Chat {
    let client = database.pool.get().await.expect("connection");
    database.engine.transcripts.chat(&client, &person.identity, id).await.expect("chat")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_group_dissolves_when_its_second_to_last_bot_goes(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let first = bot(database, &ada, &ada.space_id, "First").await;
    let second = bot(database, &ada, &ada.space_id, "Second").await;
    let third = bot(database, &ada, &ada.space_id, "Third").await;
    let launch = database
      .engine
      .transcripts
      .create_group(&ada.identity, group(&ada.space_id, "Launch", &[&first, &second, &third]))
      .await
      .expect("create group");
    assert_eq!((launch.title.as_str(), launch.bot_ids.len()), ("Launch", 3));
    let all = chats(database, &ada).await;
    assert_eq!(all.len(), 5, "the default bot, three bots and the group");
    assert_eq!(all[0].id, launch.id, "a new chat starts at the top");
    assert_eq!(all[1].bot_ids, [third.as_str()], "a bot's own chat has the bot's id");
    assert_eq!(all[1].id, third);

    database.engine.delete_bot(&ada.identity, &first).await.expect("delete first");
    let all = chats(database, &ada).await;
    let launch_now = all.iter().find(|chat| chat.id == launch.id).expect("the group stays with two bots");
    assert_eq!(launch_now.bot_ids, [second.clone(), third.clone()]);
    assert!(!all.iter().any(|chat| chat.id == first), "a bot's own chat goes with it");

    database.engine.delete_bot(&ada.identity, &second).await.expect("delete second");
    let all = chats(database, &ada).await;
    assert!(!all.iter().any(|chat| chat.id == launch.id), "a group under two bots dissolves");
    assert!(all.iter().any(|chat| chat.id == third), "the remaining bot keeps its own chat");
    let members = database
      .pool
      .get()
      .await
      .expect("connection")
      .query_one("SELECT count(*) FROM thread_bots", &[])
      .await
      .expect("count");
    assert_eq!(members.get::<_, i64>(0), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn members_of_one_space_keep_their_own_state(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    share(database, &ada, &bob).await;
    let shared = bot(database, &ada, &ada.space_id, "Shared").await;
    let marker = say(database, &ada, &shared, "Hello").await;
    let threads = &database.engine.transcripts;

    let ada_section = threads
      .create_section(
        &ada.identity,
        CreateSection {
          space_id: ada.space_id.clone(),
          name: "Ops".into(),
        },
      )
      .await
      .expect("ada's section");
    let bob_section = threads
      .create_section(
        &bob.identity,
        CreateSection {
          space_id: ada.space_id.clone(),
          name: "Mine".into(),
        },
      )
      .await
      .expect("bob's section");
    assert_eq!(threads.sections(&ada.identity).await.expect("ada sections"), from_ref(&ada_section));
    assert_eq!(threads.sections(&bob.identity).await.expect("bob sections"), from_ref(&bob_section));

    let snoozed_until = 4_102_444_800_000;
    threads
      .set_state(
        &ada.identity,
        &shared,
        ChatState {
          pinned: Some(true),
          unread: Some(true),
          unread_marker: Some(Some(marker.clone())),
          snoozed_until: Some(Some(snoozed_until)),
          section_id: Some(Some(ada_section.id.clone())),
          ..state()
        },
      )
      .await
      .expect("ada's state");
    let ada_chat = chat(database, &ada, &shared).await;
    assert_eq!(
      (
        ada_chat.pinned,
        ada_chat.unread,
        ada_chat.snoozed_until,
        ada_chat.section_id.as_deref(),
        ada_chat.unread_marker.as_deref()
      ),
      (
        true,
        true,
        Some(snoozed_until),
        Some(ada_section.id.as_str()),
        Some(marker.as_str())
      )
    );
    let bob_chat = chat(database, &bob, &shared).await;
    assert_eq!(
      (
        bob_chat.pinned,
        bob_chat.unread,
        bob_chat.archived,
        bob_chat.snoozed_until,
        bob_chat.section_id,
        bob_chat.unread_marker
      ),
      (false, false, false, None, None, None),
      "bob sees none of ada's state"
    );

    assert!(matches!(
      threads
        .set_state(
          &bob.identity,
          &shared,
          ChatState {
            section_id: Some(Some(ada_section.id.clone())),
            ..state()
          }
        )
        .await,
      Err(Error::InvalidRelationship)
    ));
    threads
      .set_state(
        &bob.identity,
        &shared,
        ChatState {
          section_id: Some(Some(bob_section.id.clone())),
          ..state()
        },
      )
      .await
      .expect("bob's own section");

    let lab = database
      .engine
      .tenancy
      .create_space(&ada.identity, &ada.organization_id, Create { name: "Lab".into() })
      .await
      .expect("second space");
    let lab_bot = bot(database, &ada, &lab.id, "Lab bot").await;
    let lab_message = say(database, &ada, &lab_bot, "Over here").await;
    assert!(
      matches!(
        threads
          .set_state(
            &ada.identity,
            &shared,
            ChatState {
              unread_marker: Some(Some(lab_message)),
              ..state()
            }
          )
          .await,
        Err(Error::InvalidRelationship)
      ),
      "a marker is a message of the chat itself"
    );
    assert!(matches!(
      threads
        .set_state(
          &ada.identity,
          &shared,
          ChatState {
            unread_marker: Some(Some("message-1".into())),
            ..state()
          }
        )
        .await,
      Err(Error::InvalidMessageId(_))
    ));
    assert!(
      matches!(
        threads
          .set_state(
            &ada.identity,
            &lab_bot,
            ChatState {
              section_id: Some(Some(ada_section.id.clone())),
              ..state()
            }
          )
          .await,
        Err(Error::InvalidRelationship)
      ),
      "a section of another space cannot hold the chat"
    );
    assert!(matches!(
      threads.set_state(&bob.identity, &lab_bot, state()).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      threads.delete_section(&bob.identity, &ada_section.id).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      threads
        .rename_section(&bob.identity, &ada_section.id, RenameSection { name: "Stolen".into() })
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      threads
        .create_section(
          &bob.identity,
          CreateSection {
            space_id: lab.id.clone(),
            name: "Intruder".into()
          }
        )
        .await,
      Err(Error::NotFound)
    ));

    threads
      .delete_section(&ada.identity, &ada_section.id)
      .await
      .expect("delete section");
    let ada_chat = chat(database, &ada, &shared).await;
    assert_eq!(ada_chat.section_id, None, "its chats return to the plain list");
    assert!(ada_chat.pinned, "and keep the rest of their state");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn partial_chat_updates_preserve_other_fields(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let id = bot(database, &ada, &ada.space_id, "Bot").await;
    let threads = &database.engine.transcripts;
    let (pinned, unread) = tokio::join!(
      threads.set_state(
        &ada.identity,
        &id,
        ChatState {
          pinned: Some(true),
          ..state()
        }
      ),
      threads.set_state(
        &ada.identity,
        &id,
        ChatState {
          unread: Some(true),
          ..state()
        }
      ),
    );
    pinned.expect("pin");
    unread.expect("mark unread");
    let saved = chat(database, &ada, &id).await;
    assert_eq!((saved.pinned, saved.unread), (true, true));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn reordering_places_chats_and_new_ones_start_on_top(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let one = bot(database, &ada, &ada.space_id, "One").await;
    let two = bot(database, &ada, &ada.space_id, "Two").await;
    let threads = &database.engine.transcripts;
    let ids: Vec<String> = chats(database, &ada).await.into_iter().map(|chat| chat.id).collect();
    assert_eq!(ids[..2], [two.clone(), one.clone()]);

    let mut order = ids.clone();
    order.reverse();
    threads
      .reorder(&ada.identity, ChatOrder { chat_ids: order.clone() })
      .await
      .expect("reorder");
    let placed: Vec<String> = chats(database, &ada).await.into_iter().map(|chat| chat.id).collect();
    assert_eq!(placed, order);

    assert!(matches!(
      threads
        .reorder(
          &bob.identity,
          ChatOrder {
            chat_ids: vec![one.clone()]
          }
        )
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      threads
        .reorder(
          &ada.identity,
          ChatOrder {
            chat_ids: vec![two.clone(), "missing".into()]
          }
        )
        .await,
      Err(Error::NotFound)
    ));
    let still: Vec<String> = chats(database, &ada).await.into_iter().map(|chat| chat.id).collect();
    assert_eq!(still, order, "a refused order changes nothing");

    let newest = bot(database, &ada, &ada.space_id, "Newest").await;
    assert_eq!(chats(database, &ada).await[0].id, newest);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn groups_take_bots_of_their_space_up_to_ten(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let first = bot(database, &ada, &ada.space_id, "First").await;
    let second = bot(database, &ada, &ada.space_id, "Second").await;
    let elsewhere = bot(database, &bob, &bob.space_id, "Elsewhere").await;
    let threads = &database.engine.transcripts;

    assert!(matches!(
      threads
        .create_group(&ada.identity, group(&ada.space_id, "Mixed", &[&first, &elsewhere]))
        .await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      threads
        .create_group(&ada.identity, group(&bob.space_id, "Foreign", &[&first, &second]))
        .await,
      Err(Error::NotFound)
    ));
    assert_eq!(chats(database, &ada).await.len(), 3, "a refused group leaves nothing behind");

    let launch = threads
      .create_group(&ada.identity, group(&ada.space_id, "Launch", &[&first, &second]))
      .await
      .expect("create group");
    assert!(matches!(
      threads
        .join_group(&bob.identity, &launch.id, JoinGroup { bot_id: elsewhere.clone() })
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      threads
        .join_group(&ada.identity, &launch.id, JoinGroup { bot_id: elsewhere.clone() })
        .await,
      Err(Error::InvalidRelationship)
    ));
    let same = threads
      .join_group(&ada.identity, &launch.id, JoinGroup { bot_id: first.clone() })
      .await
      .expect("a member joining again");
    assert_eq!(same.bot_ids, [first.clone(), second.clone()]);

    let mut members = vec![first.clone(), second.clone()];
    while members.len() < GROUP_BOTS_MAX as usize {
      let next = bot(database, &ada, &ada.space_id, &format!("Member {}", members.len())).await;
      let joined = threads
        .join_group(&ada.identity, &launch.id, JoinGroup { bot_id: next.clone() })
        .await
        .expect("join");
      members.push(next);
      assert_eq!(joined.bot_ids, members);
    }
    let extra = bot(database, &ada, &ada.space_id, "Extra").await;
    assert!(matches!(
      threads.join_group(&ada.identity, &launch.id, JoinGroup { bot_id: extra }).await,
      Err(Error::InvalidRelationship)
    ));

    assert!(matches!(threads.delete_group(&ada.identity, &first).await, Err(Error::BotThread)));
    assert!(matches!(
      threads.delete_group(&bob.identity, &launch.id).await,
      Err(Error::NotFound)
    ));
    threads.delete_group(&ada.identity, &launch.id).await.expect("delete group");
    assert!(!chats(database, &ada).await.iter().any(|chat| chat.id == launch.id));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_thread_belongs_to_one_bot_or_has_one_name(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bot_id = bot(database, &ada, &ada.space_id, "Bot").await;
    let client = database.pool.get().await.expect("connection");
    for (id, bot_id, name) in [("both", Some(bot_id.as_str()), Some("Name")), ("neither", None, None)] {
      let refused = client
        .execute(
          "INSERT INTO threads (id, organization_id, space_id, bot_id, name) VALUES ($1, $2, $3, $4, $5)",
          &[&id, &ada.organization_id, &ada.space_id, &bot_id, &name],
        )
        .await;
      assert!(refused.is_err(), "{id}");
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_space_deletes_its_threads_sections_and_states(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let lab = database
      .engine
      .tenancy
      .create_space(&ada.identity, &ada.organization_id, Create { name: "Lab".into() })
      .await
      .expect("space");
    let first = bot(database, &ada, &lab.id, "First").await;
    let second = bot(database, &ada, &lab.id, "Second").await;
    let threads = &database.engine.transcripts;
    let section = threads
      .create_section(
        &ada.identity,
        CreateSection {
          space_id: lab.id.clone(),
          name: "Ops".into(),
        },
      )
      .await
      .expect("section");
    let launch = threads
      .create_group(&ada.identity, group(&lab.id, "Launch", &[&first, &second]))
      .await
      .expect("group");
    threads
      .set_state(
        &ada.identity,
        &launch.id,
        ChatState {
          pinned: Some(true),
          section_id: Some(Some(section.id)),
          ..state()
        },
      )
      .await
      .expect("state");

    let client = database.pool.get().await.expect("connection");
    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&lab.id])
      .await
      .expect("delete space");
    for table in ["threads", "thread_bots", "sections", "thread_states"] {
      let row = client
        .query_one(format!("SELECT count(*) FROM {table} WHERE space_id = $1").as_str(), &[&lab.id])
        .await
        .expect("count");
      assert_eq!(row.get::<_, i64>(0), 0, "{table}");
    }
    let remaining = chats(database, &ada).await;
    assert_eq!(remaining.len(), 1, "only the default bot's chat is left");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_run_reads_the_threads_its_caller_reaches(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let first = bot(database, &ada, &ada.space_id, "First").await;
    let second = bot(database, &ada, &ada.space_id, "Second").await;
    let transcripts = &database.engine.transcripts;
    let launch = transcripts
      .create_group(&ada.identity, group(&ada.space_id, "Launch", &[&second, &first]))
      .await
      .expect("create group");

    let reader = transcripts.reader(&ada.identity);
    let direct = reader
      .thread(&ThreadId::from(first.clone()))
      .await
      .expect("read")
      .expect("own chat");
    assert_eq!(direct.kind, ThreadKind::Direct(BotId::from(first.clone())));
    let read = reader
      .thread(&ThreadId::from(launch.id.clone()))
      .await
      .expect("read")
      .expect("group");
    assert_eq!(
      read.kind,
      ThreadKind::Group {
        name: "Launch".into(),
        bots: vec![BotId::from(second), BotId::from(first)],
      }
    );
    assert!(reader.thread(&ThreadId::from("missing".to_owned())).await.expect("read").is_none());
    let strangers = transcripts.reader(&bob.identity);
    assert!(strangers.thread(&ThreadId::from(launch.id)).await.expect("read").is_none());
  }
}
