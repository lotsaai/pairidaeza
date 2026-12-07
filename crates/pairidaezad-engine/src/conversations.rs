//! Conversations: threads, group chats, sections and each user's own state of them.

use std::{collections::HashMap, time::SystemTime};

use bot_runtime::{BotId, ConversationState, Thread, ThreadId, ThreadKind};
use deadpool_postgres::{Client, Transaction};
use pairidaezad_storage::{
  DeleteGroup, DeleteSection, DissolveSmallGroups, GetThread, GetThreadRow, InsertBotThread, InsertGroup, InsertGroupBot, InsertGroupBots,
  InsertSection, ListChats, ListGroupBotIds, ListGroupBots, ListSections, LockGroup, RenameSection as RenameSectionQuery,
  SetThreadPositions, UpsertThreadState,
};
use protocol::{BotDefinition, Chat, ChatOrder, ChatState, CreateGroup, CreateSection, GROUP_BOTS_MAX, JoinGroup, RenameSection, Section};
use uuid::Uuid;

use crate::{Error, Identity, Result};

/// Chats, group chats and sections for one caller, who reaches a thread only through membership of its space.
#[derive(Debug)]
pub struct ConversationService<'a> {
  client: &'a mut Client,
}

impl<'a> ConversationService<'a> {
  /// Construct a conversation service without accessing the database.
  pub fn new(client: &'a mut Client) -> Self {
    Self { client }
  }
}

fn millis(time: SystemTime) -> Result<u64> {
  Ok(u64::try_from(jiff::Timestamp::try_from(time)?.as_millisecond())?)
}

fn system_time(millis: u64) -> Result<SystemTime> {
  Ok(SystemTime::from(jiff::Timestamp::from_millisecond(i64::try_from(millis)?)?))
}

/// Starts a bot's own conversation, which has the bot's id.
pub(crate) async fn insert_direct(transaction: &Transaction<'_>, organization_id: &str, space_id: &str, bot_id: &str) -> Result<()> {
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

/// Dissolves the groups of a space that hold fewer than two bots, as a bot deletion leaves them.
pub(crate) async fn dissolve_small_groups(transaction: &Transaction<'_>, space_id: &str) -> Result<()> {
  DissolveSmallGroups::builder()
    .space_id(space_id)
    .build()
    .query_many(transaction)
    .await?;
  Ok(())
}

/// The threads a caller reaches, as a bot run reads them.
#[derive(Debug)]
pub struct ConversationReader<'a> {
  client: &'a Client,
  caller: &'a Identity,
}

impl<'a> ConversationReader<'a> {
  /// Construct a reader of the threads `caller` reaches, without accessing the database.
  pub fn new(client: &'a Client, caller: &'a Identity) -> Self {
    Self { client, caller }
  }
}

impl ConversationState for ConversationReader<'_> {
  type Error = Error;

  async fn thread(&self, id: &ThreadId) -> Result<Option<Thread>> {
    let row = GetThread::builder()
      .issuer(&self.caller.issuer)
      .subject(&self.caller.subject)
      .id(id.as_str())
      .build()
      .query_opt(self.client)
      .await?;
    let Some(row) = row else { return Ok(None) };
    let kind = match (row.bot_id, row.name) {
      (Some(bot_id), _) => ThreadKind::Direct(BotId::from(bot_id)),
      (None, Some(name)) => ThreadKind::Group {
        name,
        bots: ListGroupBotIds::builder()
          .thread_id(&row.id)
          .build()
          .query_many(self.client)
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

impl ConversationService<'_> {
  /// The caller's chats in their sidebar order: reordered chats by position, after the ones never reordered, newest first.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn chats(&self, caller: &Identity) -> Result<Vec<Chat>> {
    let mut groups: HashMap<String, Vec<BotId>> = HashMap::new();
    for row in ListGroupBots::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&*self.client)
      .await?
    {
      groups.entry(row.thread_id).or_default().push(BotId::from(row.bot_id));
    }
    let rows = ListChats::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&*self.client)
      .await?;
    rows
      .into_iter()
      .map(|row| {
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
          bot_ids: thread.participants().iter().map(|bot| bot.as_str().to_owned()).collect(),
          id: thread.id.into_string(),
          title,
          preview: String::new(),
          time: String::new(),
          space_id: row.space_id,
          pinned: row.pinned,
          unread: row.unread,
          archived: row.archived,
          section_id: row.section_id,
          snoozed_until: row.snoozed_until.map(millis).transpose()?,
          unread_marker: row.unread_marker,
        })
      })
      .collect()
  }

  async fn chat(&self, caller: &Identity, id: &str) -> Result<Chat> {
    self
      .chats(caller)
      .await?
      .into_iter()
      .find(|chat| chat.id == id)
      .ok_or(Error::NotFound)
  }

  /// Create a group chat of bots of one space the caller belongs to; it starts at the top of their list.
  ///
  /// # Errors
  /// Returns not found for a space the caller is not in, an invalid relationship for a bot of another space, or a database error.
  pub async fn create_group(&mut self, caller: &Identity, request: CreateGroup) -> Result<Chat> {
    let id = Uuid::now_v7().to_string();
    let transaction = self.client.transaction().await?;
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
    self.chat(caller, &id).await
  }

  /// Add a bot of the group's space to a group chat; a bot already in it changes nothing.
  ///
  /// # Errors
  /// Returns not found, an invalid relationship for a full group or a bot of another space, or a database error.
  pub async fn join_group(&mut self, caller: &Identity, id: &str, request: JoinGroup) -> Result<Chat> {
    let transaction = self.client.transaction().await?;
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
    self.chat(caller, id).await
  }

  /// Delete a group chat the caller reaches.
  ///
  /// # Errors
  /// Returns not found, a bot-thread error for a bot's own chat (deleted with the bot), or a database error.
  pub async fn delete_group(&self, caller: &Identity, id: &str) -> Result<()> {
    let deleted = DeleteGroup::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&*self.client)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match self.thread(caller, id).await? {
      Some(_) => Err(Error::BotThread),
      None => Err(Error::NotFound),
    }
  }

  async fn thread(&self, caller: &Identity, id: &str) -> Result<Option<GetThreadRow>> {
    Ok(
      GetThread::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .id(id)
        .build()
        .query_opt(&*self.client)
        .await?,
    )
  }

  /// Replace the caller's state of a chat; the section must be one of theirs in the chat's space.
  ///
  /// # Errors
  /// Returns not found, an invalid relationship for a section that is not the caller's in the chat's space, or a database error.
  pub async fn set_state(&self, caller: &Identity, id: &str, state: ChatState) -> Result<()> {
    let snoozed_until = state.snoozed_until.map(system_time).transpose()?;
    let saved = UpsertThreadState::builder()
      .pinned(state.pinned)
      .archived(state.archived)
      .unread(state.unread)
      .unread_marker(state.unread_marker.as_deref())
      .snoozed_until(snoozed_until.as_ref())
      .section_id(state.section_id.as_deref())
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&*self.client)
      .await?;
    if saved.is_some() {
      return Ok(());
    }
    match self.thread(caller, id).await? {
      Some(_) => Err(Error::InvalidRelationship),
      None => Err(Error::NotFound),
    }
  }

  /// Give each listed chat the position of its place in the list; every chat must be one the caller reaches.
  ///
  /// # Errors
  /// Returns not found when a listed chat is not the caller's, or a database error.
  pub async fn reorder(&mut self, caller: &Identity, order: ChatOrder) -> Result<()> {
    let transaction = self.client.transaction().await?;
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
      .query_many(&*self.client)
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
      .query_opt(&*self.client)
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
      .query_opt(&*self.client)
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
      .query_opt(&*self.client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{AccessService, Coordinator, test_database::Database};
  use deadpool_postgres::Object;
  use protocol::{Create, CreateBot, User};
  use std::slice::from_ref;
  use test_context::test_context;

  /// A signed-in user with their personal organization's default space.
  struct Person {
    identity: Identity,
    user_id: String,
    organization_id: String,
    space_id: String,
  }

  async fn sign_in(client: &mut Object, subject: &str) -> Person {
    let identity = Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    };
    let profile: User = serde_json::from_value(serde_json::json!({
      "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
    }))
    .expect("profile");
    let user_id = Coordinator::new(client).sign_in(&identity, &profile).await.expect("sign in");
    let organization = AccessService::new(client)
      .organizations(&user_id)
      .await
      .expect("organizations")
      .remove(0);
    let space_id = organization
      .spaces
      .iter()
      .find(|space| space.is_default)
      .expect("default space")
      .id
      .clone();
    Person {
      identity,
      user_id,
      organization_id: organization.id,
      space_id,
    }
  }

  /// Makes `guest` a member of `host`'s default space.
  async fn share(client: &Object, host: &Person, guest: &Person) {
    client
      .execute(
        "INSERT INTO organization_members (organization_id, user_id, role) VALUES ($1, $2, 'member')",
        &[&host.organization_id, &guest.user_id],
      )
      .await
      .expect("organization member");
    client
      .execute(
        "INSERT INTO space_members (space_id, organization_id, user_id, role) VALUES ($1, $2, $3, 'member')",
        &[&host.space_id, &host.organization_id, &guest.user_id],
      )
      .await
      .expect("space member");
  }

  async fn bot(client: &mut Object, person: &Person, space_id: &str, name: &str) -> String {
    let definition: BotDefinition = serde_json::from_value(serde_json::json!({"name": name, "color": "#123456"})).expect("definition");
    Coordinator::new(client)
      .create_bot(
        &person.identity,
        CreateBot {
          space_id: space_id.into(),
          parent_bot_id: None,
          definition,
        },
      )
      .await
      .expect("create bot")
      .id
  }

  fn group(space_id: &str, name: &str, bot_ids: &[&String]) -> CreateGroup {
    CreateGroup {
      space_id: space_id.into(),
      name: name.into(),
      bot_ids: bot_ids.iter().map(|id| (*id).clone()).collect(),
    }
  }

  fn state() -> ChatState {
    ChatState {
      pinned: false,
      archived: false,
      unread: false,
      unread_marker: None,
      snoozed_until: None,
      section_id: None,
    }
  }

  async fn chats(client: &mut Object, person: &Person) -> Vec<Chat> {
    ConversationService::new(client).chats(&person.identity).await.expect("chats")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_group_dissolves_when_its_second_to_last_bot_goes(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let first = bot(&mut client, &ada, &ada.space_id, "First").await;
    let second = bot(&mut client, &ada, &ada.space_id, "Second").await;
    let third = bot(&mut client, &ada, &ada.space_id, "Third").await;
    let launch = ConversationService::new(&mut client)
      .create_group(&ada.identity, group(&ada.space_id, "Launch", &[&first, &second, &third]))
      .await
      .expect("create group");
    assert_eq!((launch.title.as_str(), launch.bot_ids.len()), ("Launch", 3));
    let all = chats(&mut client, &ada).await;
    assert_eq!(all.len(), 5, "the default bot, three bots and the group");
    assert_eq!(all[0].id, launch.id, "a new chat starts at the top");
    assert_eq!(all[1].bot_ids, [third.as_str()], "a bot's own chat has the bot's id");
    assert_eq!(all[1].id, third);

    Coordinator::new(&mut client)
      .delete_bot(&ada.identity, &first)
      .await
      .expect("delete first");
    let all = chats(&mut client, &ada).await;
    let launch_now = all.iter().find(|chat| chat.id == launch.id).expect("the group stays with two bots");
    assert_eq!(launch_now.bot_ids, [second.clone(), third.clone()]);
    assert!(!all.iter().any(|chat| chat.id == first), "a bot's own chat goes with it");

    Coordinator::new(&mut client)
      .delete_bot(&ada.identity, &second)
      .await
      .expect("delete second");
    let all = chats(&mut client, &ada).await;
    assert!(!all.iter().any(|chat| chat.id == launch.id), "a group under two bots dissolves");
    assert!(all.iter().any(|chat| chat.id == third), "the remaining bot keeps its own chat");
    let members = client.query_one("SELECT count(*) FROM thread_bots", &[]).await.expect("count");
    assert_eq!(members.get::<_, i64>(0), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn members_of_one_space_keep_their_own_state(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let bob = sign_in(&mut client, "bob").await;
    share(&client, &ada, &bob).await;
    let shared = bot(&mut client, &ada, &ada.space_id, "Shared").await;
    let threads = ConversationService::new(&mut client);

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
          pinned: true,
          unread: true,
          unread_marker: Some("message-1".into()),
          snoozed_until: Some(snoozed_until),
          section_id: Some(ada_section.id.clone()),
          ..state()
        },
      )
      .await
      .expect("ada's state");
    let ada_chat = threads.chat(&ada.identity, &shared).await.expect("ada's chat");
    assert_eq!(
      (
        ada_chat.pinned,
        ada_chat.unread,
        ada_chat.snoozed_until,
        ada_chat.section_id.as_deref(),
        ada_chat.unread_marker.as_deref()
      ),
      (true, true, Some(snoozed_until), Some(ada_section.id.as_str()), Some("message-1"))
    );
    let bob_chat = threads.chat(&bob.identity, &shared).await.expect("bob's chat");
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
            section_id: Some(ada_section.id.clone()),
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
          section_id: Some(bob_section.id.clone()),
          ..state()
        },
      )
      .await
      .expect("bob's own section");

    let mut tenancy = AccessService::new(&mut client);
    let lab = tenancy
      .create_space(&ada.identity, &ada.organization_id, Create { name: "Lab".into() })
      .await
      .expect("second space");
    let lab_bot = bot(&mut client, &ada, &lab.id, "Lab bot").await;
    let threads = ConversationService::new(&mut client);
    assert!(
      matches!(
        threads
          .set_state(
            &ada.identity,
            &lab_bot,
            ChatState {
              section_id: Some(ada_section.id.clone()),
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
    let ada_chat = threads.chat(&ada.identity, &shared).await.expect("ada's chat");
    assert_eq!(ada_chat.section_id, None, "its chats return to the plain list");
    assert!(ada_chat.pinned, "and keep the rest of their state");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn reordering_places_chats_and_new_ones_start_on_top(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let bob = sign_in(&mut client, "bob").await;
    let one = bot(&mut client, &ada, &ada.space_id, "One").await;
    let two = bot(&mut client, &ada, &ada.space_id, "Two").await;
    let mut threads = ConversationService::new(&mut client);
    let ids: Vec<String> = threads
      .chats(&ada.identity)
      .await
      .expect("chats")
      .into_iter()
      .map(|chat| chat.id)
      .collect();
    assert_eq!(ids[..2], [two.clone(), one.clone()]);

    let mut order = ids.clone();
    order.reverse();
    threads
      .reorder(&ada.identity, ChatOrder { chat_ids: order.clone() })
      .await
      .expect("reorder");
    let placed: Vec<String> = threads
      .chats(&ada.identity)
      .await
      .expect("chats")
      .into_iter()
      .map(|chat| chat.id)
      .collect();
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
    let still: Vec<String> = threads
      .chats(&ada.identity)
      .await
      .expect("chats")
      .into_iter()
      .map(|chat| chat.id)
      .collect();
    assert_eq!(still, order, "a refused order changes nothing");

    let newest = bot(&mut client, &ada, &ada.space_id, "Newest").await;
    assert_eq!(chats(&mut client, &ada).await[0].id, newest);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn groups_take_bots_of_their_space_up_to_ten(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let bob = sign_in(&mut client, "bob").await;
    let first = bot(&mut client, &ada, &ada.space_id, "First").await;
    let second = bot(&mut client, &ada, &ada.space_id, "Second").await;
    let elsewhere = bot(&mut client, &bob, &bob.space_id, "Elsewhere").await;
    let mut threads = ConversationService::new(&mut client);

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
    assert_eq!(
      threads.chats(&ada.identity).await.expect("chats").len(),
      3,
      "a refused group leaves nothing behind"
    );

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
      let next = bot(&mut client, &ada, &ada.space_id, &format!("Member {}", members.len())).await;
      let joined = ConversationService::new(&mut client)
        .join_group(&ada.identity, &launch.id, JoinGroup { bot_id: next.clone() })
        .await
        .expect("join");
      members.push(next);
      assert_eq!(joined.bot_ids, members);
    }
    let extra = bot(&mut client, &ada, &ada.space_id, "Extra").await;
    let mut threads = ConversationService::new(&mut client);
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
    assert!(
      !threads
        .chats(&ada.identity)
        .await
        .expect("chats")
        .iter()
        .any(|chat| chat.id == launch.id)
    );
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_thread_belongs_to_one_bot_or_has_one_name(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let bot_id = bot(&mut client, &ada, &ada.space_id, "Bot").await;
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
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let lab = AccessService::new(&mut client)
      .create_space(&ada.identity, &ada.organization_id, Create { name: "Lab".into() })
      .await
      .expect("space");
    let first = bot(&mut client, &ada, &lab.id, "First").await;
    let second = bot(&mut client, &ada, &lab.id, "Second").await;
    let mut threads = ConversationService::new(&mut client);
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
          pinned: true,
          section_id: Some(section.id),
          ..state()
        },
      )
      .await
      .expect("state");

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
    let remaining = chats(&mut client, &ada).await;
    assert_eq!(remaining.len(), 1, "only the default bot's chat is left");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_run_reads_the_threads_its_caller_reaches(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let bob = sign_in(&mut client, "bob").await;
    let first = bot(&mut client, &ada, &ada.space_id, "First").await;
    let second = bot(&mut client, &ada, &ada.space_id, "Second").await;
    let launch = ConversationService::new(&mut client)
      .create_group(&ada.identity, group(&ada.space_id, "Launch", &[&second, &first]))
      .await
      .expect("create group");

    let reader = ConversationReader::new(&client, &ada.identity);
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
    let strangers = ConversationReader::new(&client, &bob.identity);
    assert!(strangers.thread(&ThreadId::from(launch.id)).await.expect("read").is_none());
  }
}
