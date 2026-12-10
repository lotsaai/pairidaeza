//! The engine: the tenancy, bots, transcripts, runs, credentials and key management services, the bot runtime it hosts, and the
//! operations whose effects cross them.
//!
//! Each service owns its own rows and rules, and none calls another. The bot runtime owns every rule of bot conversations and runs,
//! over the engine's data. Whatever a change of the engine's settings must cause in the runtime happens here, in one unit of work on
//! the host: a default space starts with the default bot and its conversation, a new bot starts a conversation, and a deleted bot
//! takes its conversation and its place in groups with it.

use bot_runtime::{Bot, BotId, Host, Runtime, Session, SpaceId, Work};
use deadpool_postgres::{Pool, Transaction};
use futures_util::FutureExt;
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;
use pairidaezad_storage::Listener;
use protocol::{BotDefinition, Create, CreateBot, Organization, SaveModelCredential, StoredBot, User};
use uuid::Uuid;

use crate::{
  Bots, Credentials, Error, Identity, KeyManagement, Result, Runs, Tenancy, Transcripts,
  host::{Postgres, PostgresHost, PostgresStore},
  ids::Named,
  tenancy::DefaultSpace,
};

/// The application's services over one database, cipher and search index, and the bot runtime `R` they host.
#[derive(Clone, Debug)]
pub struct Engine<R> {
  /// Users, organizations and spaces.
  pub tenancy: Tenancy,
  /// The bots of each space.
  pub bots: Bots,
  /// Each person's own state of their chats, and the search of a space's messages.
  pub transcripts: Transcripts,
  /// Each user's model API keys, sealed under the user's keyring.
  pub credentials: Credentials,
  /// The keyrings that seal each space's content and each user's credentials.
  pub keys: KeyManagement,
  /// The sealed task prompts of each space.
  pub runs: Runs,
  pub(crate) runtime: R,
  pub(crate) host: PostgresHost,
}

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// The services over the database behind `pool`, sealing content with `cipher`, indexing messages with `index` and hearing of new
  /// events through `listener`, and the bot runtime `runtime` builds over them, without accessing any of them.
  pub fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex, listener: Listener, runtime: impl FnOnce(PostgresHost) -> R) -> Self {
    let host = PostgresHost::new(Postgres::new(pool.clone(), cipher.clone(), index.clone()), listener);
    Self {
      tenancy: Tenancy::new(pool.clone()),
      bots: Bots::new(pool.clone()),
      transcripts: Transcripts::new(pool.clone(), cipher.clone(), index),
      credentials: Credentials::new(pool.clone(), cipher.clone()),
      keys: KeyManagement::new(pool.clone(), cipher.clone()),
      runs: Runs::new(pool, cipher),
      runtime: runtime(host.clone()),
      host,
    }
  }

  /// Record a verified identity and give it, on first sight, a personal organization whose default space holds the default bot.
  /// Answers the user's id.
  ///
  /// Idempotent: later calls refresh the stored userinfo profile and create nothing else.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn sign_in(&self, identity: &Identity, profile: &User) -> Result<Uuid> {
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    let user_id = self.tenancy.upsert_user(work.client(), identity, profile).await?;
    if let Some(space) = self
      .tenancy
      .found_personal_organization(work.client(), user_id, &profile.name)
      .await?
    {
      self.seed_default_space(&mut work, &space, user_id).await?;
    }
    work.commit().await?;
    Ok(user_id)
  }

  /// Create an organization the caller owns, with its default space and that space's default bot.
  ///
  /// # Errors
  /// Returns a missing user, database or serialization error.
  pub async fn create_organization(&self, identity: &Identity, request: Create) -> Result<Organization> {
    let mut session = self.host.session().await?;
    let user_id = self.tenancy.user_id(session.client(), identity).await?;
    let mut work = session.begin().await?;
    let space = self.tenancy.found_team_organization(work.client(), user_id, &request.name).await?;
    self.seed_default_space(&mut work, &space, user_id).await?;
    work.commit().await?;
    self.tenancy.organization(session.client(), user_id, space.organization_id).await
  }

  /// Store the caller's model connection `id`, refusing a provider the bot runtime does not serve.
  ///
  /// # Errors
  /// Returns an unsupported-provider error, a missing-key error for a new connection without a key, or the errors of saving.
  pub async fn save_connection(&self, caller: &Identity, id: &str, request: SaveModelCredential) -> Result<()> {
    if !self.runtime.serves(&request.provider) {
      return Err(Error::UnsupportedProvider {
        provider: request.provider,
      });
    }
    self.credentials.save(caller, id, request).await
  }

  /// Create a bot in a space the caller belongs to, with its own conversation; its parent must be in the same space. When a model is
  /// set up for the caller, the bot introduces itself in its conversation.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub async fn create_bot(&self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    let stored = self.bots.insert(work.client(), caller, request).await?;
    let bot = Bot {
      id: stored.id.named()?,
      parent_bot_id: stored.parent_bot_id.as_deref().map(Named::named).transpose()?,
      definition: stored.definition.clone(),
    };
    let space: SpaceId = stored.space_id.named()?;
    // Boxed: the compiler cannot yet prove a future over a unit of work is `Send` for every lifetime (rust-lang/rust#100013).
    self.runtime.start_bot(&mut work, Some(caller), &bot, &space).boxed().await?;
    work.commit().await?;
    Ok(stored)
  }

  /// Delete a bot, with its own conversation and its place in group chats; bots it created stay, without a parent, and a group its
  /// leaving would leave under two bots is deleted.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete_bot(&self, caller: &Identity, id: &str) -> Result<()> {
    let bot: BotId = id.parse().map_err(Error::UnknownId)?;
    let mut session = self.host.session().await?;
    let mut work = session.begin().await?;
    self.runtime.end_bot(&mut work, &bot).boxed().await?;
    self.bots.delete(work.client(), caller, *bot.as_ref()).await?;
    work.commit().await?;
    Ok(())
  }

  /// Starts a default space off with the default bot and its conversation; the bot introduces itself to nobody.
  async fn seed_default_space(&self, work: &mut PostgresStore<Transaction<'_>>, space: &DefaultSpace, user_id: Uuid) -> Result<()> {
    let id = self
      .bots
      .insert_default(work.client(), space.organization_id, space.space_id, user_id)
      .await?;
    let bot = Bot {
      id: BotId::from(id),
      parent_bot_id: None,
      definition: BotDefinition::default(),
    };
    let space = SpaceId::from(space.space_id);
    Ok(self.runtime.start_bot(work, None, &bot, &space).boxed().await?)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::Database;
  use protocol::{OrganizationRole, SpaceRole};
  use test_context::test_context;

  fn owner(subject: &str) -> Identity {
    Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    }
  }

  fn profile(name: &str) -> User {
    serde_json::from_value(serde_json::json!({
      "id": "issuer|subject", "name": name, "email": format!("{name}@example.com"), "emailVerified": true
    }))
    .expect("profile")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn concurrent_first_sign_ins_create_one_personal_organization(database: &mut Database) {
    let ada = owner("ada");
    let ada_profile = profile("Ada");
    let engine = &database.engine;
    let (a, b) = tokio::join!(engine.sign_in(&ada, &ada_profile), engine.sign_in(&ada, &ada_profile));
    let user_id = a.expect("first sign-in");
    assert_eq!(b.expect("second sign-in"), user_id);

    let mut later = profile("Ada L");
    later.picture = Some("https://example.com/ada.png".into());
    later.locale = Some("en".into());
    let again = engine.sign_in(&ada, &later).await.expect("later sign-in");
    assert_eq!(again, user_id);
    let client = database.pool.get().await.expect("connection");
    let stored = client
      .query_one("SELECT name, picture, locale FROM users WHERE id = $1", &[&user_id])
      .await
      .expect("stored profile");
    assert_eq!(stored.get::<_, String>(0), "Ada L");
    assert_eq!(stored.get::<_, Option<String>>(1).as_deref(), Some("https://example.com/ada.png"));
    assert_eq!(stored.get::<_, Option<String>>(2).as_deref(), Some("en"));

    let organizations = engine.tenancy.organizations(user_id).await.expect("organizations");
    assert_eq!(organizations.len(), 1);
    let organization = &organizations[0];
    assert_eq!(organization.name, "Ada");
    assert!(organization.is_personal);
    assert_eq!(organization.role, OrganizationRole::Owner);
    assert_eq!(organization.spaces.len(), 1);
    let space = &organization.spaces[0];
    assert_eq!(space.name, "Personal");
    assert!(space.is_default);
    assert_eq!(space.role, SpaceRole::Owner);
    let counts = client
      .query_one("SELECT (SELECT count(*) FROM bots), (SELECT count(*) FROM threads)", &[])
      .await
      .expect("counts");
    assert_eq!(
      (counts.get::<_, i64>(0), counts.get::<_, i64>(1)),
      (1, 1),
      "one default bot with its own conversation, however many sign-ins raced"
    );
  }
}
