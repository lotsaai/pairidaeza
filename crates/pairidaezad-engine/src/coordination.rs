//! Coordination: the operations whose effects cross slices.
//!
//! Each slice owns its own rows and rules. Whatever one slice's change must cause in another happens here, in one transaction:
//! a default space starts with the default bot and its conversation, a new bot starts a conversation, and a deleted bot takes
//! its conversation and its place in groups with it.

use deadpool_postgres::{Client, Transaction};
use protocol::{Create, CreateBot, Organization, StoredBot, User};

use crate::{
  AccessService, BotService, Error, Identity, Result,
  access::{self, DefaultSpace},
  bots, conversations,
};

/// Operations that span access, bots and conversations, using a caller-owned PostgreSQL connection.
#[derive(Debug)]
pub struct Coordinator<'a> {
  client: &'a mut Client,
}

impl<'a> Coordinator<'a> {
  /// Construct a coordinator without accessing the database.
  pub fn new(client: &'a mut Client) -> Self {
    Self { client }
  }
}

/// Starts a default space off with the default bot and its conversation.
async fn seed_default_space(transaction: &Transaction<'_>, space: &DefaultSpace, user_id: &str) -> Result<()> {
  let bot_id = bots::insert_default_bot(transaction, &space.organization_id, &space.space_id, user_id).await?;
  conversations::insert_direct(transaction, &space.organization_id, &space.space_id, &bot_id).await
}

impl Coordinator<'_> {
  /// Record a verified identity and give it, on first sight, a personal organization whose default space holds the default bot.
  ///
  /// Idempotent: later calls refresh the stored userinfo profile and create nothing else.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn sign_in(&mut self, identity: &Identity, profile: &User) -> Result<String> {
    let transaction = self.client.transaction().await?;
    let user_id = access::upsert_user(&transaction, identity, profile).await?;
    if let Some(space) = access::found_personal_organization(&transaction, &user_id, &profile.name).await? {
      seed_default_space(&transaction, &space, &user_id).await?;
    }
    transaction.commit().await?;
    Ok(user_id)
  }

  /// Create an organization the caller owns, with its default space and that space's default bot.
  ///
  /// # Errors
  /// Returns a missing user, database or serialization error.
  pub async fn create_organization(&mut self, identity: &Identity, request: Create) -> Result<Organization> {
    let user_id = AccessService::new(&mut *self.client).user_id(identity).await?;
    let transaction = self.client.transaction().await?;
    let space = access::found_team_organization(&transaction, &user_id, &request.name).await?;
    seed_default_space(&transaction, &space, &user_id).await?;
    transaction.commit().await?;
    AccessService::new(&mut *self.client)
      .organization(&user_id, &space.organization_id)
      .await
  }

  /// Create a bot in a space the caller belongs to, with its own conversation; its parent must be in the same space.
  ///
  /// # Errors
  /// Returns an invalid relationship, database, or serialization error.
  pub async fn create_bot(&mut self, caller: &Identity, request: CreateBot) -> Result<StoredBot> {
    BotService::new(&mut *self.client).check_parent(caller, &request).await?;
    let transaction = self.client.transaction().await?;
    let created = bots::insert(&transaction, caller, request).await?;
    conversations::insert_direct(&transaction, &created.organization_id, &created.bot.space_id, &created.bot.id).await?;
    transaction.commit().await?;
    Ok(created.bot)
  }

  /// Delete a bot, with its own conversation and its place in group chats; bots it created stay, without a parent, and a group left
  /// under two bots is dissolved.
  ///
  /// # Errors
  /// Returns a default-bot, missing bot, or database error.
  pub async fn delete_bot(&mut self, caller: &Identity, id: &str) -> Result<()> {
    let transaction = self.client.transaction().await?;
    if let Some(space_id) = bots::delete(&transaction, caller, id).await? {
      conversations::dissolve_small_groups(&transaction, &space_id).await?;
      transaction.commit().await?;
      return Ok(());
    }
    transaction.rollback().await?;
    match BotService::new(&mut *self.client).get(caller, id).await? {
      Some(_) => Err(Error::DefaultBot),
      None => Err(Error::NotFound),
    }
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
    let mut first = database.pool.get().await.expect("connection");
    let mut second = database.pool.get().await.expect("connection");
    let user_id = {
      let mut first_coordinator = Coordinator::new(&mut first);
      let mut second_coordinator = Coordinator::new(&mut second);
      let (a, b) = tokio::join!(
        first_coordinator.sign_in(&ada, &ada_profile),
        second_coordinator.sign_in(&ada, &ada_profile),
      );
      let user_id = a.expect("first sign-in");
      assert_eq!(b.expect("second sign-in"), user_id);
      user_id
    };

    let mut later = profile("Ada L");
    later.picture = Some("https://example.com/ada.png".into());
    later.locale = Some("en".into());
    let again = Coordinator::new(&mut first).sign_in(&ada, &later).await.expect("later sign-in");
    assert_eq!(again, user_id);
    let stored = first
      .query_one("SELECT name, picture, locale FROM users WHERE id = $1", &[&user_id])
      .await
      .expect("stored profile");
    assert_eq!(stored.get::<_, String>(0), "Ada L");
    assert_eq!(stored.get::<_, Option<String>>(1).as_deref(), Some("https://example.com/ada.png"));
    assert_eq!(stored.get::<_, Option<String>>(2).as_deref(), Some("en"));

    let organizations = AccessService::new(&mut first).organizations(&user_id).await.expect("organizations");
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
    let counts = first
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
