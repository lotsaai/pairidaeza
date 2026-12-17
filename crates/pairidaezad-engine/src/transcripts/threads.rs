use bot_runtime::{MessageId, ThreadStore};
use deadpool_postgres::GenericClient;
use jiff::Timestamp;
use pairidaezad_storage::{
  DeleteSection, GetThread, GetThreadRow, InsertSection, ListSections, RenameSection as RenameSectionQuery, SetThreadPositions,
  UpsertThreadState,
};
use protocol::{Chat, ChatOrder, ChatState, CreateSection, RenameSection, Section};
use uuid::Uuid;
use validator::Validate;

use super::Transcripts;
use crate::{Error, Identity, Result, ids::Named};

fn timestamp(millis: u64) -> Result<Timestamp> {
  Ok(Timestamp::from_millisecond(i64::try_from(millis)?)?)
}

impl Transcripts {
  /// The caller's chats in their sidebar order: reordered chats by position, after the ones never reordered, newest first.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn chats(&self, caller: &Identity) -> Result<Vec<Chat>> {
    self.data.session().await?.chats(caller).await
  }

  pub(crate) async fn thread(&self, client: &impl GenericClient, caller: &Identity, id: Uuid) -> Result<Option<GetThreadRow>> {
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
    let id: Uuid = id.named()?;
    let snoozed_until = state.snoozed_until.flatten().map(timestamp).transpose()?;
    let unread_marker = state
      .unread_marker
      .as_ref()
      .and_then(Option::as_deref)
      .map(MessageId::parse)
      .transpose()?;
    let section_id: Option<Uuid> = state
      .section_id
      .as_ref()
      .and_then(Option::as_deref)
      .map(Named::related)
      .transpose()?;
    let client = self.pool.get().await?;
    let saved = UpsertThreadState::builder()
      .pinned(state.pinned)
      .archived(state.archived)
      .unread(state.unread)
      .unread_marker(unread_marker.map(|marker| *marker.as_ref()))
      .snoozed_until(snoozed_until.as_ref())
      .section_id(section_id)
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
  /// Returns an invalid request, not found when a listed chat is not the caller's, or a database error.
  pub async fn reorder(&self, caller: &Identity, order: ChatOrder) -> Result<()> {
    order.validate()?;
    let chat_ids: Vec<Uuid> = order.chat_ids.iter().map(|id| id.named()).collect::<Result<_>>()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let placed = SetThreadPositions::builder()
      .chat_ids(&chat_ids)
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
    self.sections_in(&self.pool.get().await?, caller).await
  }

  /// The caller's sections, oldest first, read on `client`.
  pub(crate) async fn sections_in(&self, client: &impl GenericClient, caller: &Identity) -> Result<Vec<Section>> {
    let rows = ListSections::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(client)
      .await?;
    Ok(
      rows
        .into_iter()
        .map(|row| Section {
          id: row.id.to_string(),
          space_id: row.space_id.to_string(),
          name: row.name,
        })
        .collect(),
    )
  }

  /// Create a section in a space the caller belongs to.
  ///
  /// # Errors
  /// Returns an invalid request, not found for a space the caller is not in, or a database error.
  pub async fn create_section(&self, caller: &Identity, mut request: CreateSection) -> Result<Section> {
    request.normalize();
    request.validate()?;
    let space_id: Uuid = request.space_id.named()?;
    let row = InsertSection::builder()
      .id(Uuid::now_v7())
      .name(&request.name)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(space_id)
      .build()
      .query_opt(&self.pool.get().await?)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(Section {
      id: row.id.to_string(),
      space_id: row.space_id.to_string(),
      name: row.name,
    })
  }

  /// Rename one of the caller's sections.
  ///
  /// # Errors
  /// Returns an invalid request, not found or a database error.
  pub async fn rename_section(&self, caller: &Identity, id: &str, mut request: RenameSection) -> Result<Section> {
    request.normalize();
    request.validate()?;
    let id: Uuid = id.named()?;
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
      id: row.id.to_string(),
      space_id: row.space_id.to_string(),
      name: row.name,
    })
  }

  /// Delete one of the caller's sections; its chats return to the plain list.
  ///
  /// # Errors
  /// Returns not found or a database error.
  pub async fn delete_section(&self, caller: &Identity, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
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
  use crate::test_database::{Database, Person, bot, say, share, sign_in_with_model as sign_in, uuid};
  use protocol::{Create, CreateGroup, GROUP_BOTS_MAX, JoinGroup};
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
    let found = chats(database, person).await.into_iter().find(|chat| chat.id == id);
    found.expect("chat")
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
    let threads = &database.engine;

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

    let launch = database
      .engine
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
    let same = database
      .engine
      .join_group(&ada.identity, &launch.id, JoinGroup { bot_id: first.clone() })
      .await
      .expect("a member joining again");
    assert_eq!(same.bot_ids, [first.clone(), second.clone()]);

    let mut members = vec![first.clone(), second.clone()];
    while members.len() < GROUP_BOTS_MAX as usize {
      let next = bot(database, &ada, &ada.space_id, &format!("Member {}", members.len())).await;
      let joined = database
        .engine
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
    database.engine.delete_group(&ada.identity, &launch.id).await.expect("delete group");
    assert!(!chats(database, &ada).await.iter().any(|chat| chat.id == launch.id));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_thread_belongs_to_one_bot_or_has_one_name(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bot_id = uuid(&bot(database, &ada, &ada.space_id, "Bot").await);
    let client = database.pool.get().await.expect("connection");
    for (why, bot_id, name) in [("both", Some(bot_id), Some("Name")), ("neither", None, None)] {
      let refused = client
        .execute(
          "INSERT INTO threads (id, organization_id, space_id, bot_id, name) VALUES ($1, $2, $3, $4, $5)",
          &[&Uuid::now_v7(), &uuid(&ada.organization_id), &uuid(&ada.space_id), &bot_id, &name],
        )
        .await;
      assert!(refused.is_err(), "{why}");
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
    let launch = database
      .engine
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
      .execute("DELETE FROM spaces WHERE id = $1", &[&uuid(&lab.id)])
      .await
      .expect("delete space");
    for table in ["threads", "thread_bots", "sections", "thread_states"] {
      let row = client
        .query_one(
          format!("SELECT count(*) FROM {table} WHERE space_id = $1").as_str(),
          &[&uuid(&lab.id)],
        )
        .await
        .expect("count");
      assert_eq!(row.get::<_, i64>(0), 0, "{table}");
    }
    let remaining = chats(database, &ada).await;
    assert_eq!(remaining.len(), 1, "only the default bot's chat is left");
  }
}
