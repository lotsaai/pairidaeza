use deadpool_postgres::Client;
use pairidaezad_storage::{DeleteBot, GetBot, InsertBot, ListBots, UpdateBot};
use protocol::{BotDefinition, ComputerMode, CreateBot, ReplyMode, SaveBot, StoredBot};
use uuid::Uuid;

use crate::{Error, Result};

/// A verified identity: the access token's issuer and subject.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
  /// Identity provider issuer.
  pub issuer: String,
  /// Subject within the issuer.
  pub subject: String,
}

/// Bot operations for one caller, who reaches a bot only through membership of its space.
#[derive(Debug)]
pub struct BotService<'a> {
  client: &'a Client,
}

impl<'a> BotService<'a> {
  /// Construct a bot service without accessing the database.
  pub fn new(client: &'a Client) -> Self {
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
      .query_many(self.client)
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
      .query_opt(self.client)
      .await?;
    row.map(|row| Ok(stored_bot!(row))).transpose()
  }

  /// Create a bot in a space the caller belongs to; its parent must be in the same space.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub async fn create(&self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    if let Some(parent_id) = &request.parent_bot_id {
      let parent = self.get(caller, parent_id).await?.ok_or(Error::InvalidRelationship)?;
      if parent.space_id != request.space_id {
        return Err(Error::InvalidRelationship);
      }
    }
    let definition = serde_json::to_value(request.definition)?;
    let row = InsertBot::builder()
      .id(&Uuid::now_v7().to_string())
      .parent_bot_id(request.parent_bot_id.as_deref())
      .definition(&definition)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(&request.space_id)
      .build()
      .query_opt(self.client)
      .await?
      .ok_or(Error::InvalidRelationship)?;
    Ok(stored_bot!(row))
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
      .query_opt(self.client)
      .await?;
    if let Some(row) = row {
      return Ok(stored_bot!(row));
    }
    match self.get(caller, id).await? {
      Some(bot) => Err(Error::Conflict(Box::new(bot))),
      None => Err(Error::NotFound),
    }
  }

  /// Delete a bot; bots it created stay, without a parent.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete(&self, caller: &Identity, id: &str) -> Result<()> {
    let deleted = DeleteBot::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(self.client)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match self.get(caller, id).await? {
      Some(_) => Err(Error::DefaultBot),
      None => Err(Error::NotFound),
    }
  }
}

/// The bot every space starts with; the same values a new bot gets in the UI.
pub(crate) fn default_bot() -> BotDefinition {
  BotDefinition {
    name: "Assistant".into(),
    description: String::new(),
    instructions: String::new(),
    color: "#F5A03C".into(),
    avatar_set: None,
    notify_on_finish: true,
    computer_mode: ComputerMode::Team,
    model: None,
    thinking_level: None,
    memory_scope: None,
    voice_id: None,
    auto_speak: false,
    team_chat_ambient_enabled: false,
    team_chat_rules: String::new(),
    cross_space_communication: true,
    daily_check_ins: true,
    fleet_management: true,
    reply_mode: ReplyMode::Chat,
    disabled_builtin_tools: Vec::new(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{TenancyService, test_database::Database};
  use deadpool_postgres::Object;
  use protocol::User;
  use test_context::test_context;

  fn definition(name: &str) -> BotDefinition {
    serde_json::from_value(serde_json::json!({"name": name, "color": "#123456"})).expect("definition")
  }

  fn create(space_id: &str, parent_bot_id: Option<&str>, name: &str) -> CreateBot {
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
    let mut tenancy = TenancyService::new(client);
    let user_id = tenancy.ensure_user(&identity, &profile).await.expect("sign in");
    let organizations = tenancy.organizations(&user_id).await.expect("organizations");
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
    let service = BotService::new(&client);

    let [assistant]: [StoredBot; 1] = service.list(&ada).await.expect("list").try_into().expect("one default bot");
    assert!(assistant.is_default);
    assert_eq!(assistant.space_id, ada_space);
    assert_eq!(assistant.definition.name, "Assistant");

    let parent = service
      .create(&ada, create(&ada_space, None, "Parent"))
      .await
      .expect("create parent");
    assert!(service.get(&bob, &parent.id).await.expect("other member").is_none());
    assert!(matches!(
      service.create(&ada, create(&bob_space, None, "Intruder")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      service.create(&bob, create(&bob_space, Some(&parent.id), "Across")).await,
      Err(Error::InvalidRelationship)
    ));
    assert!(matches!(
      service.save(&bob, &parent.id, save(parent.revision, "Stolen")).await,
      Err(Error::NotFound)
    ));
    assert!(matches!(service.delete(&bob, &parent.id).await, Err(Error::NotFound)));
    assert_eq!(service.list(&bob).await.expect("bob's bots").len(), 1);

    let child = service
      .create(&ada, create(&ada_space, Some(&parent.id), "Child"))
      .await
      .expect("create child");
    let saved = service.save(&ada, &child.id, save(child.revision, "Edited")).await.expect("save");
    assert_eq!(saved.revision, 1);
    let stale = service
      .save(&ada, &child.id, save(child.revision, "Stale"))
      .await
      .expect_err("conflict");
    assert!(matches!(&stale, Error::Conflict(bot) if bot.definition.name == "Edited" && bot.revision == 1));

    assert!(matches!(service.delete(&ada, &assistant.id).await, Err(Error::DefaultBot)));
    service.delete(&ada, &parent.id).await.expect("delete parent");
    let child = service.get(&ada, &child.id).await.expect("get child").expect("child stays");
    assert_eq!(child.parent_bot_id, None);
    assert_eq!(service.list(&ada).await.expect("list").len(), 2);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_space_deletes_its_bots(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let (ada, space) = sign_in(&mut client, "ada").await;
    BotService::new(&client)
      .create(&ada, create(&space, None, "Doomed"))
      .await
      .expect("create");
    client
      .execute("DELETE FROM spaces WHERE id = $1", &[&space])
      .await
      .expect("delete space");
    assert!(BotService::new(&client).list(&ada).await.expect("list").is_empty());
    let row = client.query_one("SELECT count(*) FROM bots", &[]).await.expect("count bots");
    assert_eq!(row.get::<_, i64>(0), 0);
  }
}
