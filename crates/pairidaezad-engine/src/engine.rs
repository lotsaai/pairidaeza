//! The engine: the tenancy, bots, transcripts, credentials and key management services, and the operations whose effects cross
//! them.
//!
//! Each service owns its own rows and rules, and none calls another. Whatever one service's change must cause in another happens
//! here, in one transaction: a default space starts with the default bot and its conversation, a new bot starts a conversation, and
//! a deleted bot takes its conversation and its place in groups with it.

use deadpool_postgres::{Pool, Transaction};
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;
use protocol::{Create, CreateBot, Organization, StoredBot, User};

use crate::{Bots, Credentials, Identity, KeyManagement, Result, Tenancy, Transcripts, tenancy::DefaultSpace};

/// The application's services over one database, cipher and search index.
#[derive(Clone, Debug)]
pub struct Engine {
  /// Users, organizations and spaces.
  pub tenancy: Tenancy,
  /// The bots of each space.
  pub bots: Bots,
  /// The conversations of each space and their messages.
  pub transcripts: Transcripts,
  /// Each user's model API keys, sealed under the user's keyring.
  pub credentials: Credentials,
  /// The keyrings that seal each space's content and each user's credentials.
  pub keys: KeyManagement,
  pool: Pool,
}

impl Engine {
  /// The services over the database behind `pool`, sealing content with `cipher` and indexing messages with `index`, without
  /// accessing any of them.
  pub fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex) -> Self {
    Self {
      tenancy: Tenancy::new(pool.clone()),
      bots: Bots::new(pool.clone()),
      transcripts: Transcripts::new(pool.clone(), cipher.clone(), index),
      credentials: Credentials::new(pool.clone(), cipher.clone()),
      keys: KeyManagement::new(pool.clone(), cipher),
      pool,
    }
  }

  /// Record a verified identity and give it, on first sight, a personal organization whose default space holds the default bot.
  /// Answers the user's id.
  ///
  /// Idempotent: later calls refresh the stored userinfo profile and create nothing else.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn sign_in(&self, identity: &Identity, profile: &User) -> Result<String> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let user_id = self.tenancy.upsert_user(&transaction, identity, profile).await?;
    if let Some(space) = self
      .tenancy
      .found_personal_organization(&transaction, &user_id, &profile.name)
      .await?
    {
      self.seed_default_space(&transaction, &space, &user_id).await?;
    }
    transaction.commit().await?;
    Ok(user_id)
  }

  /// Create an organization the caller owns, with its default space and that space's default bot.
  ///
  /// # Errors
  /// Returns a missing user, database or serialization error.
  pub async fn create_organization(&self, identity: &Identity, request: Create) -> Result<Organization> {
    let mut client = self.pool.get().await?;
    let user_id = self.tenancy.user_id(&client, identity).await?;
    let transaction = client.transaction().await?;
    let space = self.tenancy.found_team_organization(&transaction, &user_id, &request.name).await?;
    self.seed_default_space(&transaction, &space, &user_id).await?;
    transaction.commit().await?;
    self.tenancy.organization(&client, &user_id, &space.organization_id).await
  }

  /// Create a bot in a space the caller belongs to, with its own conversation; its parent must be in the same space.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub async fn create_bot(&self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let created = self.bots.insert(&transaction, caller, request).await?;
    self
      .transcripts
      .open_direct(&transaction, &created.organization_id, &created.bot.space_id, &created.bot.id)
      .await?;
    transaction.commit().await?;
    Ok(created.bot)
  }

  /// Delete a bot, with its own conversation and its place in group chats; bots it created stay, without a parent, and a group left
  /// under two bots is dissolved.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete_bot(&self, caller: &Identity, id: &str) -> Result<()> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let space_id = self.bots.delete(&transaction, caller, id).await?;
    self.transcripts.dissolve_small_groups(&transaction, &space_id).await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Starts a default space off with the default bot and its conversation.
  async fn seed_default_space(&self, transaction: &Transaction<'_>, space: &DefaultSpace, user_id: &str) -> Result<()> {
    let bot_id = self
      .bots
      .insert_default(transaction, &space.organization_id, &space.space_id, user_id)
      .await?;
    self
      .transcripts
      .open_direct(transaction, &space.organization_id, &space.space_id, &bot_id)
      .await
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

    let organizations = engine.tenancy.organizations(&user_id).await.expect("organizations");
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
