//! Bots: the caller's reading and saving of durable definitions, and the bot state a run reads.

use bot_runtime::{Bot, BotId, BotState, default_bot};
use deadpool_postgres::{Client, Transaction};
use pairidaezad_storage::{DeleteBot, GetBot, InsertBot, InsertDefaultBot, ListBots, UpdateBot};
use protocol::{CreateBot, SaveBot, StoredBot};
use uuid::Uuid;

use crate::{Error, Identity, Result};

/// Bot operations for one caller, who reaches a bot only through membership of its space.
#[derive(Debug)]
pub struct BotService<'a> {
  client: &'a mut Client,
}

impl<'a> BotService<'a> {
  /// Construct a bot service without accessing the database.
  pub fn new(client: &'a mut Client) -> Self {
    Self { client }
  }
}

macro_rules! stored_bot {
  ($row:expr) => {{
    let row = $row;
    StoredBot {
      id: row.id,
      space_id: row.space_id,
      parent_bot_id: row.parent_bot_id,
      is_default: row.is_default,
      revision: u64::try_from(row.revision)?,
      created_at: jiff::Timestamp::try_from(row.created_at)?.to_string(),
      updated_at: jiff::Timestamp::try_from(row.updated_at)?.to_string(),
      definition: serde_json::from_value(row.definition)?,
    }
  }};
}

impl BotService<'_> {
  /// List the bots of every space the caller belongs to.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn list(&self, caller: &Identity) -> Result<Vec<StoredBot>> {
    let rows = ListBots::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&*self.client)
      .await?;
    rows.into_iter().map(|row| Ok(stored_bot!(row))).collect()
  }

  /// Get a bot in a space the caller belongs to.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn get(&self, caller: &Identity, id: &str) -> Result<Option<StoredBot>> {
    let row = GetBot::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&*self.client)
      .await?;
    row.map(|row| Ok(stored_bot!(row))).transpose()
  }

  /// Save a bot at the requested revision.
  ///
  /// # Errors
  /// Returns a conflict, missing bot, database, or stored-data error.
  pub async fn save(&self, caller: &Identity, id: &str, request: SaveBot) -> Result<StoredBot> {
    let revision = i64::try_from(request.revision)?;
    let definition = serde_json::to_value(request.definition)?;
    let row = UpdateBot::builder()
      .definition(&definition)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .revision(revision)
      .build()
      .query_opt(&*self.client)
      .await?;
    if let Some(row) = row {
      return Ok(stored_bot!(row));
    }
    match self.get(caller, id).await? {
      Some(bot) => Err(Error::Conflict(Box::new(bot))),
      None => Err(Error::NotFound),
    }
  }

  /// Check that a new bot's parent, when it has one, is a bot of the same space the caller reaches.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or stored-data error.
  pub(crate) async fn check_parent(&self, caller: &Identity, request: &CreateBot) -> Result<()> {
    if let Some(parent_id) = &request.parent_bot_id {
      let parent = self.get(caller, parent_id).await?.ok_or(Error::InvalidRelationship)?;
      if parent.space_id != request.space_id {
        return Err(Error::InvalidRelationship);
      }
    }
    Ok(())
  }
}

/// A bot just inserted, and the organization it belongs to.
#[derive(Debug)]
pub(crate) struct NewBot {
  pub(crate) bot: StoredBot,
  pub(crate) organization_id: String,
}

/// Inserts a bot in a space the caller belongs to.
///
/// # Errors
/// Returns an invalid relationship for a space the caller is not in, or a database or serialization error.
pub(crate) async fn insert(transaction: &Transaction<'_>, caller: &Identity, request: CreateBot) -> Result<NewBot> {
  let definition = serde_json::to_value(request.definition)?;
  let row = InsertBot::builder()
    .id(&Uuid::now_v7().to_string())
    .parent_bot_id(request.parent_bot_id.as_deref())
    .definition(&definition)
    .issuer(&caller.issuer)
    .subject(&caller.subject)
    .space_id(&request.space_id)
    .build()
    .query_opt(transaction)
    .await?
    .ok_or(Error::InvalidRelationship)?;
  let organization_id = row.organization_id.clone();
  Ok(NewBot {
    bot: stored_bot!(row),
    organization_id,
  })
}

/// Deletes a bot of the caller's that is not a default bot, returning its space.
pub(crate) async fn delete(transaction: &Transaction<'_>, caller: &Identity, id: &str) -> Result<Option<String>> {
  let deleted = DeleteBot::builder()
    .issuer(&caller.issuer)
    .subject(&caller.subject)
    .id(id)
    .build()
    .query_opt(transaction)
    .await?;
  Ok(deleted.map(|bot| bot.space_id))
}

/// Inserts the bot every space starts with, returning its id.
pub(crate) async fn insert_default_bot(
  transaction: &Transaction<'_>,
  organization_id: &str,
  space_id: &str,
  user_id: &str,
) -> Result<String> {
  Ok(
    InsertDefaultBot::builder()
      .id(&Uuid::now_v7().to_string())
      .organization_id(organization_id)
      .space_id(space_id)
      .created_by(user_id)
      .definition(&serde_json::to_value(default_bot())?)
      .build()
      .query_one(transaction)
      .await?
      .id,
  )
}

/// The bots a caller reaches, as a bot run reads them.
#[derive(Debug)]
pub struct BotReader<'a> {
  client: &'a Client,
  caller: &'a Identity,
}

impl<'a> BotReader<'a> {
  /// Construct a reader of the bots `caller` reaches, without accessing the database.
  pub fn new(client: &'a Client, caller: &'a Identity) -> Self {
    Self { client, caller }
  }
}

impl BotState for BotReader<'_> {
  type Error = Error;

  async fn bot(&self, id: &BotId) -> Result<Option<Bot>> {
    let row = GetBot::builder()
      .issuer(&self.caller.issuer)
      .subject(&self.caller.subject)
      .id(id.as_str())
      .build()
      .query_opt(self.client)
      .await?;
    row
      .map(|row| {
        Ok(Bot {
          id: BotId::from(row.id),
          parent_bot_id: row.parent_bot_id.map(BotId::from),
          definition: serde_json::from_value(row.definition)?,
        })
      })
      .transpose()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{AccessService, Coordinator, test_database::Database};
  use deadpool_postgres::Object;
  use protocol::{BotDefinition, User};
  use test_context::test_context;

  fn definition(name: &str) -> BotDefinition {
    serde_json::from_value(serde_json::json!({"name": name, "color": "#123456"})).expect("definition")
  }

  fn create_request(space_id: &str, parent_bot_id: Option<&str>, name: &str) -> CreateBot {
    CreateBot {
      space_id: space_id.into(),
      parent_bot_id: parent_bot_id.map(Into::into),
      definition: definition(name),
    }
  }

  fn save(revision: u64, name: &str) -> SaveBot {
    SaveBot {
      revision,
      definition: definition(name),
    }
  }

  async fn create(client: &mut Object, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    Coordinator::new(client).create_bot(caller, request).await
  }

  async fn delete(client: &mut Object, caller: &Identity, id: &str) -> Result<()> {
    Coordinator::new(client).delete_bot(caller, id).await
  }

  /// Signs `subject` in and returns their identity and the id of their default space.
  async fn sign_in(client: &mut Object, subject: &str) -> (Identity, String) {
    let identity = Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    };
    let profile: User = serde_json::from_value(serde_json::json!({
      "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
    }))
    .expect("profile");
    let user_id = Coordinator::new(client).sign_in(&identity, &profile).await.expect("sign in");
    let organizations = AccessService::new(client).organizations(&user_id).await.expect("organizations");
    let space = organizations[0]
      .spaces
      .iter()
      .find(|space| space.is_default)
      .expect("default space")
      .id
      .clone();
    (identity, space)
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn members_reach_bots_of_their_spaces_only(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let (ada, ada_space) = sign_in(&mut client, "ada").await;
    let (bob, bob_space) = sign_in(&mut client, "bob").await;

    let [assistant]: [StoredBot; 1] = BotService::new(&mut client)
      .list(&ada)
      .await
      .expect("list")
      .try_into()
      .expect("one default bot");
    assert!(assistant.is_default);
    assert_eq!(assistant.space_id, ada_space);
    assert_eq!(assistant.definition.name, "Assistant");

    let parent = create(&mut client, &ada, create_request(&ada_space, None, "Parent"))
      .await
      .expect("create parent");
    assert!(
      BotService::new(&mut client)
        .get(&bob, &parent.id)
        .await
        .expect("other member")
        .is_none()
    );
    assert!(matches!(
      create(&mut client, &ada, create_request(&bob_space, None, "Intruder")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      create(&mut client, &bob, create_request(&bob_space, Some(&parent.id), "Across")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      BotService::new(&mut client)
        .save(&bob, &parent.id, save(parent.revision, "Stolen"))
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(delete(&mut client, &bob, &parent.id).await, Err(Error::NotFound)));
    assert_eq!(BotService::new(&mut client).list(&bob).await.expect("bob's bots").len(), 1);

    let child = create(&mut client, &ada, create_request(&ada_space, Some(&parent.id), "Child"))
      .await
      .expect("create child");
    let service = BotService::new(&mut client);
    let saved = service.save(&ada, &child.id, save(child.revision, "Edited")).await.expect("save");
    assert_eq!(saved.revision, 1);
    let stale = service
      .save(&ada, &child.id, save(child.revision, "Stale"))
      .await
      .expect_err("conflict");
    assert!(matches!(&stale, Error::Conflict(bot) if bot.definition.name == "Edited" && bot.revision == 1));

    assert!(matches!(delete(&mut client, &ada, &assistant.id).await, Err(Error::DefaultBot)));
    delete(&mut client, &ada, &parent.id).await.expect("delete parent");
    let service = BotService::new(&mut client);
    let child = service.get(&ada, &child.id).await.expect("get child").expect("child stays");
    assert_eq!(child.parent_bot_id, None);
    assert_eq!(service.list(&ada).await.expect("list").len(), 2);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_space_deletes_its_bots(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let (ada, space) = sign_in(&mut client, "ada").await;
    create(&mut client, &ada, create_request(&space, None, "Doomed"))
      .await
      .expect("create");
    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&space])
      .await
      .expect("delete space");
    assert!(BotService::new(&mut client).list(&ada).await.expect("list").is_empty());
    let row = client.query_one("SELECT count(*) FROM bots", &[]).await.expect("count bots");
    assert_eq!(row.get::<_, i64>(0), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_run_reads_the_bots_its_caller_reaches(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let (ada, space) = sign_in(&mut client, "ada").await;
    let (bob, _) = sign_in(&mut client, "bob").await;
    let parent = create(&mut client, &ada, create_request(&space, None, "Parent"))
      .await
      .expect("create parent");
    let child = create(&mut client, &ada, create_request(&space, Some(&parent.id), "Child"))
      .await
      .expect("create child");

    let read = BotReader::new(&client, &ada)
      .bot(&BotId::from(child.id.clone()))
      .await
      .expect("read")
      .expect("ada reaches her bot");
    assert_eq!(read.id.as_str(), child.id);
    assert_eq!(read.parent_bot_id.as_ref().map(BotId::as_str), Some(parent.id.as_str()));
    assert_eq!(read.definition.name, "Child");
    assert!(
      BotReader::new(&client, &bob)
        .bot(&BotId::from(child.id))
        .await
        .expect("read")
        .is_none()
    );
  }
}
