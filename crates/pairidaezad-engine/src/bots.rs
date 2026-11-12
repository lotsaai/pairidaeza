use deadpool_postgres::Client;
use pairidaezad_storage::{DeleteBot, GetBot, InitializeOwner, InsertBot, InsertDefaultBot, ListBots, UpdateBot};
use protocol::{BotDefinition, ComputerMode, CreateBot, ReplyMode, SaveBot, StoredBot};
use uuid::Uuid;

use crate::{Error, Result};

/// Identity that owns a bot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Owner {
  /// Identity provider issuer.
  pub issuer: String,
  /// Subject within the issuer.
  pub subject: String,
}

/// Owner-scoped bot operations using a caller-owned PostgreSQL connection.
#[derive(Debug)]
pub struct BotService<'a> {
  client: &'a mut Client,
  spaces: &'a [String],
}

impl<'a> BotService<'a> {
  /// Construct an owner-scoped bot service without accessing the database.
  pub fn new(client: &'a mut Client, spaces: &'a [String]) -> Self {
    Self { client, spaces }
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
  /// List bots for an owner.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn list(&self, owner: &Owner) -> Result<Vec<StoredBot>> {
    let rows = ListBots::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .build()
      .query_many(&*self.client)
      .await?;
    rows.into_iter().map(|row| Ok(stored_bot!(row))).collect()
  }

  /// Get a bot for an owner.
  ///
  /// # Errors
  /// Returns a database or stored-data error.
  pub async fn get(&self, owner: &Owner, id: &str) -> Result<Option<StoredBot>> {
    let row = GetBot::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .id(id)
      .build()
      .query_opt(&*self.client)
      .await?;
    row.map(|row| Ok(stored_bot!(row))).transpose()
  }

  /// Create a bot for an owner.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub async fn create(&mut self, owner: &Owner, request: CreateBot) -> Result<StoredBot> {
    if !self.spaces.contains(&request.space_id) {
      return Err(Error::InvalidRelationship);
    }
    if let Some(parent_id) = &request.parent_bot_id {
      let parent = self.get(owner, parent_id).await?.ok_or(Error::InvalidRelationship)?;
      if parent.space_id != request.space_id {
        return Err(Error::InvalidRelationship);
      }
    }
    let id = Uuid::now_v7().to_string();
    let definition = serde_json::to_value(request.definition)?;
    let transaction = self.client.transaction().await?;
    InitializeOwner::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .build()
      .query_opt(&transaction)
      .await?;
    let row = InsertBot::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .id(&id)
      .space_id(&request.space_id)
      .parent_bot_id(request.parent_bot_id.as_deref())
      .definition(&definition)
      .build()
      .query_one(&transaction)
      .await?;
    let bot = stored_bot!(row);
    transaction.commit().await?;
    Ok(bot)
  }

  /// Save a bot at the requested revision.
  ///
  /// # Errors
  /// Returns a conflict, missing bot, database, or stored-data error.
  pub async fn save(&self, owner: &Owner, id: &str, request: SaveBot) -> Result<StoredBot> {
    let revision = i64::try_from(request.revision)?;
    let definition = serde_json::to_value(request.definition)?;
    let row = UpdateBot::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .id(id)
      .revision(revision)
      .definition(&definition)
      .build()
      .query_opt(&*self.client)
      .await?;
    if let Some(row) = row {
      return Ok(stored_bot!(row));
    }
    match self.get(owner, id).await? {
      Some(bot) => Err(Error::Conflict(Box::new(bot))),
      None => Err(Error::NotFound),
    }
  }

  /// Create the owner's default bot in `space_id` unless the owner already has one.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn ensure_default(&mut self, owner: &Owner, space_id: &str) -> Result<()> {
    let definition = serde_json::to_value(default_bot())?;
    let transaction = self.client.transaction().await?;
    InitializeOwner::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .build()
      .query_opt(&transaction)
      .await?;
    InsertDefaultBot::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .id(&Uuid::now_v7().to_string())
      .space_id(space_id)
      .definition(&definition)
      .build()
      .query_opt(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Delete a bot; bots it created stay, without a parent.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete(&self, owner: &Owner, id: &str) -> Result<()> {
    let deleted = DeleteBot::builder()
      .issuer(&owner.issuer)
      .subject(&owner.subject)
      .id(id)
      .build()
      .query_opt(&*self.client)
      .await?;
    if deleted.is_some() {
      return Ok(());
    }
    match self.get(owner, id).await? {
      Some(_) => Err(Error::DefaultBot),
      None => Err(Error::NotFound),
    }
  }
}

/// The bot every owner starts with; the same values a new bot gets in the UI.
fn default_bot() -> BotDefinition {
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
  use deadpool_postgres::Pool;
  use pairidaezad_storage::postgres_pool;
  use test_context::{AsyncTestContext, test_context};
  use url::Url;

  struct Database {
    admin: Pool,
    name: String,
    pool: Pool,
  }

  impl AsyncTestContext for Database {
    async fn setup() -> Self {
      let url = std::env::var("PAIRIDAEZA_DATABASE_URL").expect("database URL");
      let admin = postgres_pool(&url).expect("admin pool");
      let client = admin.get().await.expect("admin connection");
      let name = format!("bot_test_{}", Uuid::now_v7().simple());
      client
        .batch_execute(&format!("CREATE DATABASE \"{name}\""))
        .await
        .expect("create database");
      let mut database_url = Url::parse(&url).expect("database URL");
      database_url.set_path(&name);
      let status = std::process::Command::new("mise")
        .args(["run", "migration:run"])
        .env("DATABASE_URL", database_url.as_str())
        .status();
      if !matches!(status, Ok(exit) if exit.success()) {
        client
          .batch_execute(&format!("DROP DATABASE \"{name}\""))
          .await
          .expect("drop test database after migration failure");
        panic!("migration:run failed: {status:?}");
      }
      drop(client);
      let pool = postgres_pool(database_url.as_str()).expect("test database pool");
      Self { admin, name, pool }
    }

    async fn teardown(self) {
      self.pool.close();
      drop(self.pool);
      self
        .admin
        .get()
        .await
        .expect("admin connection")
        .batch_execute(&format!("DROP DATABASE \"{}\" WITH (FORCE)", self.name))
        .await
        .expect("drop database");
    }
  }

  fn definition(name: &str) -> BotDefinition {
    serde_json::from_value(serde_json::json!({"name": name, "color": "#123456"})).expect("definition")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn persists_owner_scoped_bots_and_conflicts(database: &mut Database) {
    let owner = Owner {
      issuer: "issuer".into(),
      subject: "subject".into(),
    };
    let other = Owner {
      issuer: "issuer".into(),
      subject: "other".into(),
    };
    let spaces = vec!["space".to_owned(), "other-space".to_owned()];
    let mut client = database.pool.get().await.expect("connection");
    let mut service = BotService::new(&mut client, &spaces);
    assert!(service.list(&owner).await.expect("list").is_empty());
    let parent = service
      .create(
        &owner,
        CreateBot {
          space_id: "space".into(),
          parent_bot_id: None,
          definition: definition("Parent"),
        },
      )
      .await
      .expect("create parent");
    assert!(service.get(&other, &parent.id).await.expect("other owner").is_none());
    let request = CreateBot {
      space_id: "space".into(),
      parent_bot_id: Some(parent.id.clone()),
      definition: definition("New"),
    };
    let created = service.create(&owner, request).await.expect("create");
    let saved = service
      .save(
        &owner,
        &created.id,
        SaveBot {
          revision: created.revision,
          definition: definition("Edited"),
        },
      )
      .await
      .expect("save");
    assert_eq!(saved.definition.name, "Edited");
    assert_eq!(saved.revision, 1);
    let stale = service
      .save(
        &owner,
        &created.id,
        SaveBot {
          revision: created.revision,
          definition: definition("Stale"),
        },
      )
      .await
      .expect_err("conflict");
    assert!(matches!(&stale, Error::Conflict(bot) if bot.definition.name == "Edited" && bot.revision == 1));
    assert!(matches!(
      service
        .save(
          &owner,
          "missing",
          SaveBot {
            revision: 0,
            definition: definition("Missing"),
          },
        )
        .await,
      Err(Error::NotFound)
    ));
    let invalid = CreateBot {
      space_id: "other-space".into(),
      parent_bot_id: Some(parent.id),
      definition: definition("Invalid"),
    };
    assert!(matches!(service.create(&owner, invalid).await, Err(Error::InvalidRelationship)));
    let service = BotService::new(&mut client, &spaces);
    assert_eq!(
      service
        .get(&owner, &created.id)
        .await
        .expect("reload")
        .expect("saved bot")
        .definition
        .name,
      "Edited"
    );
    assert_eq!(service.list(&owner).await.expect("list after restart").len(), 2);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn reads_and_invalid_create_do_not_write(database: &mut Database) {
    let owner = Owner {
      issuer: "issuer".into(),
      subject: "subject".into(),
    };
    let spaces = vec!["space".to_owned()];
    let mut client = database.pool.get().await.expect("connection");
    let mut service = BotService::new(&mut client, &spaces);
    assert!(service.list(&owner).await.expect("list").is_empty());
    assert!(service.get(&owner, "missing").await.expect("get").is_none());
    assert!(matches!(
      service
        .save(
          &owner,
          "missing",
          SaveBot {
            revision: 0,
            definition: definition("Missing")
          }
        )
        .await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      service
        .create(
          &owner,
          CreateBot {
            space_id: "missing".into(),
            parent_bot_id: None,
            definition: definition("Invalid"),
          }
        )
        .await,
      Err(Error::InvalidRelationship)
    ));
    let row = client
      .query_one("SELECT (SELECT count(*) FROM bot_owners), (SELECT count(*) FROM bots)", &[])
      .await
      .expect("count rows");
    assert_eq!(row.get::<_, i64>(0), 0);
    assert_eq!(row.get::<_, i64>(1), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn default_bot_is_created_once_and_survives_delete(database: &mut Database) {
    let owner = Owner {
      issuer: "issuer".into(),
      subject: "subject".into(),
    };
    let spaces = vec!["space".to_owned()];
    let mut client = database.pool.get().await.expect("connection");
    let mut service = BotService::new(&mut client, &spaces);
    service.ensure_default(&owner, "space").await.expect("seed");
    service.ensure_default(&owner, "space").await.expect("seed again");
    let bots = service.list(&owner).await.expect("list");
    let [assistant] = bots.as_slice() else {
      panic!("one default bot, got {bots:?}")
    };
    assert!(assistant.is_default);
    assert_eq!(assistant.definition.name, "Assistant");
    assert!(matches!(service.delete(&owner, &assistant.id).await, Err(Error::DefaultBot)));

    let parent = service
      .create(
        &owner,
        CreateBot {
          space_id: "space".into(),
          parent_bot_id: None,
          definition: definition("Parent"),
        },
      )
      .await
      .expect("create parent");
    let child = service
      .create(
        &owner,
        CreateBot {
          space_id: "space".into(),
          parent_bot_id: Some(parent.id.clone()),
          definition: definition("Child"),
        },
      )
      .await
      .expect("create child");
    service.delete(&owner, &parent.id).await.expect("delete parent");
    assert!(matches!(service.delete(&owner, &parent.id).await, Err(Error::NotFound)));
    let child = service.get(&owner, &child.id).await.expect("get child").expect("child stays");
    assert_eq!(child.parent_bot_id, None);
    assert_eq!(service.list(&owner).await.expect("list").len(), 2);
  }
}
