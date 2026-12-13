//! Bots: the actors of a space and their durable definitions.

use deadpool_postgres::{GenericClient, Pool, Transaction};
use pairidaezad_storage::{DeleteBot, GetBot, GetBotCreationLock, GetSpacePolicyModel, InsertBot, InsertDefaultBot, ListBots, UpdateBot};
use protocol::{BotDefinition, CreateBot, SaveBot, StoredBot};
use uuid::Uuid;

use crate::{Error, Identity, Result, ids::Named};

/// The bots of the spaces a caller belongs to; a caller reaches a bot only through membership of its space.
#[derive(Clone, Debug)]
pub struct Bots {
  pool: Pool,
}

macro_rules! stored_bot {
  ($row:expr) => {{
    let row = $row;
    StoredBot {
      id: row.id.to_string(),
      space_id: row.space_id.to_string(),
      parent_bot_id: row.parent_bot_id.map(|id| id.to_string()),
      is_default: row.is_default,
      revision: u64::try_from(row.revision)?,
      created_at: row.created_at.to_string(),
      updated_at: row.updated_at.to_string(),
      definition: serde_json::from_value(row.definition)?,
    }
  }};
}

impl Bots {
  /// Bots over the database behind `pool`, without accessing it.
  pub fn new(pool: Pool) -> Self {
    Self { pool }
  }

  /// List the bots of every space the caller belongs to.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn list(&self, caller: &Identity) -> Result<Vec<StoredBot>> {
    let rows = ListBots::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&self.pool.get().await?)
      .await?;
    rows.into_iter().map(|row| Ok(stored_bot!(row))).collect()
  }

  /// Get a bot in a space the caller belongs to.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn get(&self, caller: &Identity, id: &str) -> Result<Option<StoredBot>> {
    let Ok(id) = id.named::<Uuid>() else {
      return Ok(None);
    };
    self.get_with(&self.pool.get().await?, caller, id).await
  }

  async fn get_with(&self, client: &impl GenericClient, caller: &Identity, id: Uuid) -> Result<Option<StoredBot>> {
    let row = GetBot::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(client)
      .await?;
    row.map(|row| Ok(stored_bot!(row))).transpose()
  }

  /// Save a bot at the requested revision. While its space runs every bot on one model, the bot's own model may only be cleared or
  /// kept (rakazo `refuseLockedModelChange`).
  ///
  /// # Errors
  /// Returns a conflict, missing bot, locked model, database, or stored-data error.
  pub async fn save(&self, caller: &Identity, id: &str, request: SaveBot) -> Result<StoredBot> {
    let id: Uuid = id.named()?;
    let revision = i64::try_from(request.revision)?;
    let client = self.pool.get().await?;
    if let Some(model) = &request.definition.model {
      let current = self.get_with(&client, caller, id).await?.ok_or(Error::NotFound)?;
      let locked = GetSpacePolicyModel::builder()
        .space_id(current.space_id.named::<Uuid>()?)
        .build()
        .query_opt(&client)
        .await?;
      if locked.is_some() && current.definition.model.as_ref() != Some(model) {
        return Err(Error::ModelLocked);
      }
    }
    let definition = serde_json::to_value(request.definition)?;
    let row = UpdateBot::builder()
      .definition(&definition)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .revision(revision)
      .build()
      .query_opt(&client)
      .await?;
    if let Some(row) = row {
      return Ok(stored_bot!(row));
    }
    match self.get_with(&client, caller, id).await? {
      Some(bot) => Err(Error::Conflict(Box::new(bot))),
      None => Err(Error::NotFound),
    }
  }

  /// Inserts, in `transaction`, a bot in a space the caller belongs to; its parent, when it has one, must be a bot of the same space.
  ///
  /// # Errors
  /// Returns an invalid relationship for a space the caller is not in or a parent of another space, or a database or serialization
  /// error.
  pub(crate) async fn insert(&self, transaction: &Transaction<'_>, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    let space_id: Uuid = request.space_id.related()?;
    let parent_id: Option<Uuid> = request.parent_bot_id.as_deref().map(Named::related).transpose()?;
    if let Some(parent_id) = parent_id {
      let parent = self
        .get_with(transaction, caller, parent_id)
        .await?
        .ok_or(Error::InvalidRelationship)?;
      if parent.space_id != request.space_id {
        return Err(Error::InvalidRelationship);
      }
    }
    let definition = serde_json::to_value(request.definition)?;
    let row = InsertBot::builder()
      .id(Uuid::now_v7())
      .parent_bot_id(parent_id)
      .definition(&definition)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(space_id)
      .build()
      .query_opt(transaction)
      .await?;
    let Some(row) = row else {
      let lock = GetBotCreationLock::builder()
        .issuer(&caller.issuer)
        .subject(&caller.subject)
        .space_id(space_id)
        .build()
        .query_opt(transaction)
        .await?;
      return Err(if lock.is_some_and(|lock| lock.locked) {
        Error::BotCreationLocked
      } else {
        Error::InvalidRelationship
      });
    };
    Ok(stored_bot!(row))
  }

  /// Deletes, in `transaction`, a bot of the caller's that is not a default bot.
  ///
  /// # Errors
  /// Returns a default-bot error for a space's default bot, not found for a bot the caller does not reach, or a database error.
  pub(crate) async fn delete(&self, transaction: &Transaction<'_>, caller: &Identity, id: Uuid) -> Result<()> {
    let deleted = DeleteBot::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(transaction)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match self.get_with(transaction, caller, id).await? {
      Some(_) => Err(Error::DefaultBot),
      None => Err(Error::NotFound),
    }
  }

  /// Inserts, in `transaction`, the bot every space starts with, returning its id.
  pub(crate) async fn insert_default(
    &self,
    transaction: &Transaction<'_>,
    organization_id: Uuid,
    space_id: Uuid,
    user_id: Uuid,
  ) -> Result<Uuid> {
    Ok(
      InsertDefaultBot::builder()
        .id(Uuid::now_v7())
        .organization_id(organization_id)
        .space_id(space_id)
        .created_by(user_id)
        .definition(&serde_json::to_value(BotDefinition::default())?)
        .build()
        .query_one(transaction)
        .await?
        .id,
    )
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, uuid};
  use protocol::User;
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

  async fn create(database: &Database, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    database.engine.create_bot(caller, request).await
  }

  async fn delete(database: &Database, caller: &Identity, id: &str) -> Result<()> {
    database.engine.delete_bot(caller, id).await
  }

  /// Signs `subject` in and returns their identity and the id of their default space.
  async fn sign_in(database: &Database, subject: &str) -> (Identity, String) {
    let identity = Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    };
    let profile: User = serde_json::from_value(serde_json::json!({
      "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
    }))
    .expect("profile");
    let user_id = database.engine.sign_in(&identity, &profile).await.expect("sign in");
    let organizations = database.engine.tenancy.organizations(user_id).await.expect("organizations");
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
    let (ada, ada_space) = sign_in(database, "ada").await;
    let (bob, bob_space) = sign_in(database, "bob").await;
    let bots = &database.engine.bots;

    let [assistant]: [StoredBot; 1] = bots.list(&ada).await.expect("list").try_into().expect("one default bot");
    assert!(assistant.is_default);
    assert_eq!(assistant.space_id, ada_space);
    assert_eq!(assistant.definition.name, "Assistant");

    let parent = create(database, &ada, create_request(&ada_space, None, "Parent"))
      .await
      .expect("create parent");
    assert!(bots.get(&bob, &parent.id).await.expect("other member").is_none());
    assert!(matches!(
      create(database, &ada, create_request(&bob_space, None, "Intruder")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      create(database, &bob, create_request(&bob_space, Some(&parent.id), "Across")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      bots.save(&bob, &parent.id, save(parent.revision, "Stolen")).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(delete(database, &bob, &parent.id).await, Err(Error::NotFound)));
    assert_eq!(bots.list(&bob).await.expect("bob's bots").len(), 1);

    let child = create(database, &ada, create_request(&ada_space, Some(&parent.id), "Child"))
      .await
      .expect("create child");
    let saved = bots.save(&ada, &child.id, save(child.revision, "Edited")).await.expect("save");
    assert_eq!(saved.revision, 1);
    let stale = bots
      .save(&ada, &child.id, save(child.revision, "Stale"))
      .await
      .expect_err("conflict");
    assert!(matches!(&stale, Error::Conflict(bot) if bot.definition.name == "Edited" && bot.revision == 1));

    assert!(matches!(delete(database, &ada, &assistant.id).await, Err(Error::DefaultBot)));
    delete(database, &ada, &parent.id).await.expect("delete parent");
    let child = bots.get(&ada, &child.id).await.expect("get child").expect("child stays");
    assert_eq!(child.parent_bot_id, None);
    assert_eq!(bots.list(&ada).await.expect("list").len(), 2);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_space_deletes_its_bots(database: &mut Database) {
    let (ada, space) = sign_in(database, "ada").await;
    create(database, &ada, create_request(&space, None, "Doomed"))
      .await
      .expect("create");
    let client = database.pool.get().await.expect("connection");
    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&uuid(&space)])
      .await
      .expect("delete space");
    assert!(database.engine.bots.list(&ada).await.expect("list").is_empty());
    let row = client.query_one("SELECT count(*) FROM bots", &[]).await.expect("count bots");
    assert_eq!(row.get::<_, i64>(0), 0);
  }
}
