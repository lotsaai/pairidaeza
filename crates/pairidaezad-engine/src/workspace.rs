//! Who a person is and what their workspace opens with: their profile with the name they chose, their organizations, bots, chats
//! and sections.

use bot_runtime::{Host, Runtime, ThreadStore, Work};
use protocol::{Chat, Organization, Preferences, Section, StoredBot, User};

use crate::{Engine, Identity, Result, host::PostgresHost};

/// What a person's workspace opens with.
#[derive(Debug)]
pub struct Workspace {
  /// Who they are, with the name they chose.
  pub user: User,
  /// Their preferences.
  pub preferences: Preferences,
  /// The organizations they belong to.
  pub organizations: Vec<ManagedOrganization>,
  /// The bots of the spaces they are in.
  pub bots: Vec<StoredBot>,
  /// Their chats.
  pub chats: Vec<Chat>,
  /// Their chat list's sections.
  pub sections: Vec<Section>,
}

/// An organization a person belongs to, and whether their role there manages it.
#[derive(Debug)]
pub struct ManagedOrganization {
  /// The organization, with the person's role and spaces.
  pub organization: Organization,
  /// The person's role manages the organization.
  pub can_manage: bool,
}

/// How many times a workspace load runs before a serialization failure is the answer: each retry reads a later snapshot, so only
/// loads that keep racing writes to the same person's rows fail.
const LOAD_ATTEMPTS: usize = 5;

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// Who the person with the access token `token` is, as the identity provider tells, with the name they chose in place of the
  /// provider's.
  ///
  /// # Errors
  /// Returns a rejected token, an identity provider failure or a profile missing a claim, or a database error.
  pub async fn user(&self, caller: &Identity, token: &str) -> Result<User> {
    let user = self.userinfo.profile(caller, token).await?;
    let session = self.host.session().await?;
    self.accounts.named(session.client(), caller, user).await
  }

  /// The organizations of the person with the access token `token`, after recording them as the identity provider tells who they
  /// are: on first sight, with a personal organization.
  ///
  /// # Errors
  /// Returns a rejected token, an identity provider failure or a profile missing a claim, or a database or serialization error.
  pub async fn organizations(&self, caller: &Identity, token: &str) -> Result<Vec<Organization>> {
    let profile = self.userinfo.profile(caller, token).await?;
    let user_id = self.sign_in(caller, &profile).await?;
    self.tenancy.organizations(user_id).await
  }

  /// What the workspace of the person with the access token `token` opens with, after recording them as the identity provider tells
  /// who they are, as [`Self::organizations`] does.
  ///
  /// # Errors
  /// Returns a rejected token, an identity provider failure or a profile missing a claim, or a database, decryption or
  /// serialization error.
  pub async fn workspace(&self, caller: &Identity, token: &str) -> Result<Workspace> {
    let profile = self.userinfo.profile(caller, token).await?;
    self.workspace_of(caller, &profile).await
  }

  /// What the workspace of `caller`, whom the identity provider describes as `profile`, opens with: the sign-in is recorded and
  /// everything read in one unit of work, whose reads all see the snapshot its first statement takes (`REPEATABLE READ`), so the
  /// load never mixes data from before and after another person's change. A load refused because another transaction changed the
  /// person's rows after its snapshot runs again.
  pub(crate) async fn workspace_of(&self, caller: &Identity, profile: &User) -> Result<Workspace> {
    let mut attempt = 1;
    loop {
      match self.load_workspace(caller, profile).await {
        Err(error) if error.is_serialization_failure() && attempt < LOAD_ATTEMPTS => attempt += 1,
        loaded => return loaded,
      }
    }
  }

  async fn load_workspace(&self, caller: &Identity, profile: &User) -> Result<Workspace> {
    let mut session = self.host.session().await?;
    let mut work = session.begin_snapshot().await?;
    let user_id = self.record_sign_in(&mut work, caller, profile).await?;
    let client = work.client();
    let organizations = self.tenancy.managed_organizations(client, user_id).await?;
    let user = self.accounts.named(client, caller, profile.clone()).await?;
    let preferences = self.accounts.preferences_in(client, caller).await?;
    let bots = self.bots.list_in(client, caller).await?;
    let sections = self.transcripts.sections_in(client, caller).await?;
    let chats = work.chats(caller).await?;
    work.commit().await?;
    Ok(Workspace {
      user,
      preferences,
      organizations,
      bots,
      chats,
      sections,
    })
  }
}

#[cfg(test)]
mod tests {
  use protocol::OrganizationRole;
  use test_context::test_context;

  use super::*;
  use crate::test_database::{Database, sign_in};

  fn caller(subject: &str) -> Identity {
    Identity {
      issuer: "issuer".into(),
      subject: subject.into(),
    }
  }

  fn profile(subject: &str) -> User {
    serde_json::from_value(serde_json::json!({
      "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
    }))
    .expect("profile")
  }

  fn space_names(workspace: &Workspace) -> Vec<&str> {
    workspace
      .organizations
      .iter()
      .flat_map(|managed| &managed.organization.spaces)
      .map(|space| space.name.as_str())
      .collect()
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_workspace_load_reads_one_snapshot_whatever_commits_while_it_runs(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let client = database.pool.get().await.expect("connection");
    // While the load records the sign-in (its first statement, which takes its snapshot), another connection renames ada's space
    // and commits: a load on one snapshot still reads the old name; reads on their own connections or statements read the new one.
    let rename = format!("UPDATE spaces SET name = 'Renamed meanwhile' WHERE id = '{}'", ada.space_id);
    client
      .batch_execute(&format!(
        "CREATE EXTENSION IF NOT EXISTS dblink;
         CREATE FUNCTION rename_meanwhile() RETURNS trigger LANGUAGE plpgsql AS $body$
         BEGIN PERFORM dblink_exec('{url}', $sql${rename}$sql$); RETURN NULL; END $body$;
         CREATE TRIGGER rename_meanwhile AFTER UPDATE ON users FOR EACH ROW EXECUTE FUNCTION rename_meanwhile();",
        url = database.url,
      ))
      .await
      .expect("a rename that commits from another connection while a sign-in is recorded");

    let loaded = database.engine.workspace_of(&ada.identity, &profile("ada")).await.expect("load");
    client
      .batch_execute("DROP TRIGGER rename_meanwhile ON users")
      .await
      .expect("drop the trigger");
    let after = database
      .engine
      .workspace_of(&ada.identity, &profile("ada"))
      .await
      .expect("load again");

    assert_eq!(space_names(&loaded), ["Personal"]);
    assert_eq!(space_names(&after), ["Renamed meanwhile"], "the rename committed");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn concurrent_first_workspace_loads_both_open_the_one_personal_organization(database: &mut Database) {
    let (ada, ada_profile) = (caller("ada"), profile("ada"));
    let engine = &database.engine;

    let (first, second) = tokio::join!(engine.workspace_of(&ada, &ada_profile), engine.workspace_of(&ada, &ada_profile));

    let (first, second) = (first.expect("first load"), second.expect("second load"));
    for loaded in [&first, &second] {
      assert_eq!(loaded.organizations.len(), 1);
      assert!(loaded.organizations[0].can_manage);
      assert_eq!(loaded.organizations[0].organization.role, OrganizationRole::Owner);
      assert_eq!(loaded.bots.len(), 1, "the default bot");
    }
    assert_eq!(first.organizations[0].organization.id, second.organizations[0].organization.id);
  }
}
