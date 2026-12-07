//! A migrated PostgreSQL database per test, dropped at teardown, with a content cipher over a fixed development master key and the
//! database's keyrings, and the people, spaces and bots tests start from.

use std::{env, num::NonZeroU32, process::Command};

use deadpool_postgres::{Object, Pool};
use pairidaeza_cipher::ContentCipher;
use pairidaeza_secrets::{Keys, MasterKeyVersion, SymmetricKeyFormat, memory_secrets};
use pairidaezad_storage::{keyring_store, postgres_pool};
use protocol::{BotDefinition, CreateBot, MessageBlock, SendMessage, TextBlock, User};
use secret_vault_value::SecretValue;
use test_context::AsyncTestContext;
use url::Url;
use uuid::Uuid;

use crate::{AccessService, Coordinator, Identity, MessageService};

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

pub(crate) struct Database {
  admin: Pool,
  name: String,
  pub(crate) url: String,
  pub(crate) pool: Pool,
  pub(crate) cipher: ContentCipher,
}

impl AsyncTestContext for Database {
  async fn setup() -> Self {
    let url = env::var("PAIRIDAEZA_DATABASE_URL").expect("database URL");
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
    Self {
      admin,
      name,
      cipher: test_cipher(database_url.as_str()).await,
      url: database_url.into(),
      pool,
    }
  }

  async fn teardown(self) {
    self.cipher.shutdown().await;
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

/// A signed-in user with their personal organization's default space.
pub(crate) struct Person {
  pub(crate) identity: Identity,
  pub(crate) user_id: String,
  pub(crate) organization_id: String,
  pub(crate) space_id: String,
}

pub(crate) async fn sign_in(client: &mut Object, subject: &str) -> Person {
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
pub(crate) async fn share(client: &Object, host: &Person, guest: &Person) {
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

/// Creates a bot in `space_id` for `person`, with its own thread; returns the bot's identifier, which is its thread's too.
pub(crate) async fn bot(client: &mut Object, person: &Person, space_id: &str, name: &str) -> String {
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

/// Sends a text message from `person` to `thread_id`; returns the message's identifier.
pub(crate) async fn say(client: &Object, cipher: &ContentCipher, person: &Person, thread_id: &str, text: &str) -> String {
  let request = SendMessage {
    id: Uuid::now_v7().to_string(),
    blocks: vec![MessageBlock::Text(TextBlock { text: text.into() })],
    reply_to_message_id: None,
  };
  MessageService::new(client, cipher, &person.identity)
    .send(thread_id, request)
    .await
    .expect("send")
    .message
    .id
}
