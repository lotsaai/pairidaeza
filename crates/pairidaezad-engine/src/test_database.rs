//! A migrated PostgreSQL database per test, dropped at teardown, with a content cipher over a fixed development master key and the
//! database's keyrings, a search index over Lindera's installed dictionaries, and the people, spaces and bots tests start from.

use std::{env, num::NonZeroU32, process::Command, sync::Arc, time::Duration};

use bot_runtime::{BotId, Credential, ModelConnection, RoutineId, ThreadId};
use bot_runtime_rig::RigRuntime;
use bot_runtime_testsupport::{Member, Recorded, Workbench};
use deadpool_postgres::Pool;
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::{SearchIndex, TextAnalyzer};
use pairidaeza_secrets::{Keys, MasterKeyVersion, SymmetricKeyFormat, memory_secrets};
use pairidaezad_storage::{keyring_store, listener, postgres_pool};
use protocol::{
  BotDefinition, CreateBot, MessageBlock, ModelChoicePatch, ModelRole, ModelRolePatch, SaveModelCredential, SendMessage, TextBlock, User,
};
use secrecy::ExposeSecret;
use secret_vault_value::SecretValue;
use test_context::AsyncTestContext;
use url::Url;
use uuid::Uuid;

use crate::{Engine, Identity, host::PostgresHost};

/// The connection a test's person reaches their model through.
const CONNECTION: &str = "019b0a00-0000-7000-8000-000000000301";

/// The name of the secret that holds the test master key.
const MASTER_KEY: &str = "master-key";

/// A cipher over the keyrings of the database `database_url`, wrapped by a fixed development master key of 32 zero bytes. Two of
/// them share no unwrapped keys, as two processes do not.
pub(crate) async fn test_cipher(database_url: &str) -> ContentCipher {
  let secrets = memory_secrets([(MASTER_KEY.to_owned(), SecretValue::from(format!("{}=", "A".repeat(43))))]);
  let master = MasterKeyVersion {
    version: NonZeroU32::MIN,
    secret: MASTER_KEY.to_owned(),
  };
  let keys = Keys::local(secrets.as_ref(), "pairidaeza", &[master], SymmetricKeyFormat::Base64)
    .await
    .expect("test master key");
  ContentCipher::new(keyring_store(database_url).expect("keyring store"), keys).expect("test cipher")
}

/// A search index over `cipher`'s keyrings, with the dictionaries `search:prepare` downloads.
pub(crate) fn test_index(cipher: &ContentCipher) -> SearchIndex {
  let analyzer = TextAnalyzer::new().expect("dictionaries");
  SearchIndex::new(cipher.clone(), Arc::new(analyzer))
}

pub(crate) struct Database {
  admin: Pool,
  name: String,
  pub(crate) url: String,
  pub(crate) pool: Pool,
  pub(crate) index: SearchIndex,
  pub(crate) engine: Engine<RigRuntime<PostgresHost>>,
}

impl AsyncTestContext for Database {
  async fn setup() -> Self {
    let url = env::var("PAIRIDAEZA_TEST_DATABASE_URL").expect("test database URL");
    let admin = postgres_pool(&url).expect("admin pool");
    let client = admin.get().await.expect("admin connection");
    let name = format!("bot_test_{}", Uuid::now_v7().simple());
    client
      .batch_execute(&format!("CREATE DATABASE \"{name}\""))
      .await
      .expect("create database");
    let mut database_url = Url::parse(&url).expect("database URL");
    database_url.set_path(&name);
    let status = Command::new("mise")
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
    let cipher = test_cipher(database_url.as_str()).await;
    let index = test_index(&cipher);
    let listener = listener(database_url.as_str()).expect("listener");
    Self {
      admin,
      name,
      engine: Engine::new(pool.clone(), cipher, index.clone(), listener, RigRuntime::new),
      index,
      url: database_url.into(),
      pool,
    }
  }

  async fn teardown(self) {
    self.engine.keys.shutdown().await;
    self.pool.close();
    drop(self.engine);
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

/// A signed-in user with their personal organization's default space.
pub(crate) struct Person {
  pub(crate) identity: Identity,
  pub(crate) user_id: String,
  pub(crate) organization_id: String,
  pub(crate) space_id: String,
}

pub(crate) async fn sign_in(database: &Database, subject: &str) -> Person {
  let identity = Identity {
    issuer: "issuer".into(),
    subject: subject.into(),
  };
  let profile: User = serde_json::from_value(serde_json::json!({
    "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
  }))
  .expect("profile");
  let user_id = database.engine.sign_in(&identity, &profile).await.expect("sign in");
  let organization = database
    .engine
    .tenancy
    .organizations(user_id)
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
    user_id: user_id.to_string(),
    organization_id: organization.id,
    space_id,
  }
}

/// [`sign_in`], then gives the person a main model on a connection of theirs that no test calls, so the messages they send are taken.
pub(crate) async fn sign_in_with_model(database: &Database, subject: &str) -> Person {
  let person = sign_in(database, subject).await;
  database.set_model(&person.identity, &Recorded::uncalled()).await;
  person
}

/// The identifier `text` holds, for a test that binds it in SQL of its own.
pub(crate) fn uuid(text: &str) -> Uuid {
  Uuid::parse_str(text).expect("a UUID")
}

/// Makes `guest` a member of `host`'s default space.
pub(crate) async fn share(database: &Database, host: &Person, guest: &Person) {
  let client = database.pool.get().await.expect("connection");
  let (organization, space, user) = (uuid(&host.organization_id), uuid(&host.space_id), uuid(&guest.user_id));
  client
    .execute(
      "INSERT INTO organization_members (organization_id, user_id, role) VALUES ($1, $2, 'member')",
      &[&organization, &user],
    )
    .await
    .expect("organization member");
  client
    .execute(
      "INSERT INTO space_members (space_id, organization_id, user_id, role) VALUES ($1, $2, $3, 'member')",
      &[&space, &organization, &user],
    )
    .await
    .expect("space member");
}

/// Creates a bot in `space_id` for `person`, with its own thread; returns the bot's identifier, which is its thread's too.
pub(crate) async fn bot(database: &Database, person: &Person, space_id: &str, name: &str) -> String {
  let definition: BotDefinition = serde_json::from_value(serde_json::json!({"name": name, "color": "#123456"})).expect("definition");
  database
    .engine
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

/// Sends a text message from `person` to `thread_id`; returns the message's identifier.
pub(crate) async fn say(database: &Database, person: &Person, thread_id: &str, text: &str) -> String {
  let request = SendMessage {
    id: Uuid::now_v7().to_string(),
    blocks: vec![MessageBlock::Text(TextBlock { text: text.into() })],
    reply_to_message_id: None,
  };
  database
    .engine
    .send(&person.identity, thread_id, request)
    .await
    .expect("send")
    .message
    .id
}

impl Database {
  /// The engine over this database as another process would build it: sealing with `cipher`, which shares no unwrapped key with
  /// the database's own engine.
  pub(crate) fn engine_with(&self, cipher: ContentCipher) -> Engine<RigRuntime<PostgresHost>> {
    let listener = listener(&self.url).expect("listener");
    Engine::new(self.pool.clone(), cipher, self.index.clone(), listener, RigRuntime::new)
  }

  /// Sets `model` up as the only model `identity` chats with.
  async fn set_model(&self, identity: &Identity, model: &ModelConnection) {
    let Credential::ApiKey(key) = &model.credential else {
      panic!("a test model holds a key");
    };
    let connection: SaveModelCredential = serde_json::from_value(serde_json::json!({
      "provider": model.provider, "baseUrl": model.base_url, "apiKey": key.expose_secret()
    }))
    .expect("connection");
    self
      .engine
      .save_connection(identity, CONNECTION, connection)
      .await
      .expect("save connection");
    let main = ModelRolePatch {
      primary: Some(Some(ModelChoicePatch {
        provider: model.provider.clone(),
        model_id: model.model.clone(),
        credential_id: Some(CONNECTION.into()),
        thinking_level: None,
      })),
      ..ModelRolePatch::default()
    };
    self
      .engine
      .credentials
      .save_role(identity, ModelRole::Main, &main, None)
      .await
      .expect("save main model");
  }
}

impl Workbench for Database {
  type Host = PostgresHost;

  fn runtime(&self) -> &RigRuntime<PostgresHost> {
    &self.engine.runtime
  }

  fn host(&self) -> &PostgresHost {
    &self.engine.host
  }

  async fn person(&self, name: &str) -> Member<PostgresHost> {
    let person = sign_in(self, name).await;
    Member {
      caller: person.identity,
      space: person.space_id.parse().expect("space id"),
    }
  }

  async fn connect(&self, person: &Member<PostgresHost>, model: &ModelConnection) {
    self.set_model(&person.caller, model).await;
  }

  async fn bot(&self, person: &Member<PostgresHost>) -> BotId {
    let definition: BotDefinition = serde_json::from_value(serde_json::json!({"name": "Scout", "color": "#123456"})).expect("definition");
    let request = CreateBot {
      space_id: person.space.to_string(),
      parent_bot_id: None,
      definition,
    };
    let created = self.engine.create_bot(&person.caller, request).await.expect("create bot");
    created.id.parse().expect("bot id")
  }

  async fn share(&self, owner: &Member<PostgresHost>, guest: &Member<PostgresHost>) {
    let client = self.pool.get().await.expect("connection");
    let space = *owner.space.as_ref();
    client
      .execute(
        "INSERT INTO organization_members (organization_id, user_id, role) SELECT s.organization_id, u.id, 'member' FROM spaces s, users \
         u WHERE s.id = $1 AND u.issuer = $2 AND u.subject = $3",
        &[&space, &guest.caller.issuer, &guest.caller.subject],
      )
      .await
      .expect("organization member");
    client
      .execute(
        "INSERT INTO space_members (space_id, organization_id, user_id, role) SELECT s.id, s.organization_id, u.id, 'member' FROM \
         spaces s, users u WHERE s.id = $1 AND u.issuer = $2 AND u.subject = $3",
        &[&space, &guest.caller.issuer, &guest.caller.subject],
      )
      .await
      .expect("space member");
  }

  async fn expire_leases(&self) {
    let client = self.pool.get().await.expect("connection");
    client
      .execute("UPDATE runs SET lease_expires_at = now() - interval '1 second'", &[])
      .await
      .expect("expire");
  }

  async fn overdue(&self, routine: &RoutineId, by: Duration) {
    let client = self.pool.get().await.expect("connection");
    client
      .execute(
        "UPDATE routines SET next_run_at = next_run_at - make_interval(secs => $2) WHERE id = $1",
        &[routine.as_ref(), &by.as_secs_f64()],
      )
      .await
      .expect("overdue");
  }

  async fn signal(&self, thread: &ThreadId) {
    let client = self.pool.get().await.expect("connection");
    client
      .execute("SELECT pg_notify('thread_events', $1)", &[&thread.to_string()])
      .await
      .expect("notify");
  }
}
