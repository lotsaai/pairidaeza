use std::collections::HashMap;

use deadpool_postgres::{GenericClient, Pool, Transaction};
use pairidaezad_storage::{
  DeleteOrganization, DeleteSpace, GetOrganizationRole, GetSpaceRole, GetUserId, InsertOrganization, InsertOrganizationMember, InsertSpace,
  InsertSpaceMember, ListOrganizations, ListSpaceMembers, ListSpaces, RenameOrganization, RenameSpace, UpsertUser,
};
use protocol::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole, User};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
  Error, ManagedOrganization, Result,
  ids::Named,
  organizations::{AuditEntry, record},
};

const DEFAULT_SPACE_NAME: &str = "Personal";

/// A verified identity: the access token's issuer and subject.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
  /// Identity provider issuer.
  pub issuer: String,
  /// Subject within the issuer.
  pub subject: String,
}

/// Users, organizations and spaces, and who belongs to which.
#[derive(Clone, Debug)]
pub struct Tenancy {
  pool: Pool,
}

#[derive(Debug)]
pub(crate) struct DefaultSpace {
  pub(crate) organization_id: Uuid,
  pub(crate) space_id: Uuid,
}

impl Tenancy {
  /// Tenancy over the database behind `pool`, without accessing it.
  pub fn new(pool: Pool) -> Self {
    Self { pool }
  }

  pub(crate) async fn upsert_user(&self, transaction: &Transaction<'_>, identity: &Identity, profile: &User) -> Result<Uuid> {
    Ok(
      UpsertUser::builder()
        .id(Uuid::now_v7())
        .issuer(&identity.issuer)
        .subject(&identity.subject)
        .name(&profile.name)
        .email(&profile.email)
        .email_verified(profile.email_verified)
        .picture(profile.picture.as_deref())
        .username(profile.username.as_deref())
        .given_name(profile.given_name.as_deref())
        .family_name(profile.family_name.as_deref())
        .locale(profile.locale.as_deref())
        .build()
        .query_one(transaction)
        .await?
        .id,
    )
  }

  pub(crate) async fn found_personal_organization(
    &self,
    transaction: &Transaction<'_>,
    user_id: Uuid,
    name: &str,
  ) -> Result<Option<DefaultSpace>> {
    let created = InsertOrganization::builder()
      .id(Uuid::now_v7())
      .name(name)
      .personal_user_id(Some(user_id))
      .build()
      .query_opt(transaction)
      .await?;
    match created {
      Some(organization) => Ok(Some(self.found_organization(transaction, organization.id, user_id).await?)),
      None => Ok(None),
    }
  }

  pub(crate) async fn found_team_organization(&self, transaction: &Transaction<'_>, user_id: Uuid, name: &str) -> Result<DefaultSpace> {
    let organization_id = Uuid::now_v7();
    InsertOrganization::builder()
      .id(organization_id)
      .name(name)
      .personal_user_id(None)
      .build()
      .query_one(transaction)
      .await?;
    self.found_organization(transaction, organization_id, user_id).await
  }

  async fn found_organization(&self, transaction: &Transaction<'_>, organization_id: Uuid, user_id: Uuid) -> Result<DefaultSpace> {
    InsertOrganizationMember::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .role("owner")
      .build()
      .query_one(transaction)
      .await?;
    let space_id = self
      .insert_space(transaction, organization_id, user_id, DEFAULT_SPACE_NAME, true)
      .await?;
    Ok(DefaultSpace { organization_id, space_id })
  }

  pub(crate) async fn insert_space(
    &self,
    transaction: &Transaction<'_>,
    organization_id: Uuid,
    user_id: Uuid,
    name: &str,
    is_default: bool,
  ) -> Result<Uuid> {
    let space_id = InsertSpace::builder()
      .id(Uuid::now_v7())
      .organization_id(organization_id)
      .name(name)
      .is_default(is_default)
      .build()
      .query_one(transaction)
      .await?
      .id;
    InsertSpaceMember::builder()
      .space_id(space_id)
      .organization_id(organization_id)
      .user_id(user_id)
      .role("owner")
      .build()
      .query_one(transaction)
      .await?;
    Ok(space_id)
  }

  /// Rename an organization the caller owns or administers, at the revision they saw.
  ///
  /// # Errors
  /// Returns an invalid request, not found, forbidden, a conflict with the current organization, or a database error.
  pub async fn rename_organization(&self, identity: &Identity, organization_id: &str, mut request: Rename) -> Result<Organization> {
    request.normalize();
    request.validate()?;
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, identity).await?;
    if !Self::manages(self.organization_role(&client, organization_id, user_id).await?) {
      return Err(Error::Forbidden);
    }
    let renamed = RenameOrganization::builder()
      .name(&request.name)
      .id(organization_id)
      .revision(i64::try_from(request.revision)?)
      .build()
      .query_opt(&client)
      .await?;
    let current = self.organization(&client, user_id, organization_id).await?;
    if renamed.is_none() {
      return Err(Error::OrganizationConflict(Box::new(current)));
    }
    record(
      &client,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.renamed",
        target_type: "organization",
        target_id: organization_id.to_string(),
        target_label: Some(&current.name),
        metadata: json!({}),
      },
    )
    .await?;
    Ok(current)
  }

  /// Delete an organization the caller owns, with its spaces and their bots; a personal organization stays.
  ///
  /// # Errors
  /// Returns not found, forbidden, personal organization, or a database error.
  pub async fn delete_organization(&self, identity: &Identity, organization_id: &str) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, identity).await?;
    if self.organization_role(&client, organization_id, user_id).await? != OrganizationRole::Owner {
      return Err(Error::Forbidden);
    }
    let name = self.organization(&client, user_id, organization_id).await?.name;
    DeleteOrganization::builder()
      .id(organization_id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::PersonalOrganization)?;
    record(
      &client,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.deleted",
        target_type: "organization",
        target_id: organization_id.to_string(),
        target_label: Some(&name),
        metadata: json!({}),
      },
    )
    .await?;
    Ok(())
  }

  /// Create a space the caller owns in an organization they are a full member of.
  ///
  /// # Errors
  /// Returns an invalid request, not found, forbidden, or a database error.
  pub async fn create_space(&self, identity: &Identity, organization_id: &str, mut request: Create) -> Result<Space> {
    request.normalize();
    request.validate()?;
    let organization_id: Uuid = organization_id.named()?;
    let mut client = self.pool.get().await?;
    let user_id = self.user_id(&client, identity).await?;
    if self.organization_role(&client, organization_id, user_id).await? == OrganizationRole::Guest {
      return Err(Error::Forbidden);
    }
    let transaction = client.transaction().await?;
    let space_id = self
      .insert_space(&transaction, organization_id, user_id, &request.name, false)
      .await?;
    transaction.commit().await?;
    self.space(&client, user_id, organization_id, space_id).await
  }

  /// Rename a space the caller owns, at the revision they saw.
  ///
  /// # Errors
  /// Returns an invalid request, not found, forbidden, a conflict with the current space, or a database error.
  pub async fn rename_space(&self, identity: &Identity, organization_id: &str, space_id: &str, mut request: Rename) -> Result<Space> {
    request.normalize();
    request.validate()?;
    let (organization_id, space_id): (Uuid, Uuid) = (organization_id.named()?, space_id.named()?);
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, identity).await?;
    if self.space_role(&client, organization_id, space_id, user_id).await? != SpaceRole::Owner {
      return Err(Error::Forbidden);
    }
    let renamed = RenameSpace::builder()
      .name(&request.name)
      .id(space_id)
      .organization_id(organization_id)
      .revision(i64::try_from(request.revision)?)
      .build()
      .query_opt(&client)
      .await?;
    let current = self.space(&client, user_id, organization_id, space_id).await?;
    match renamed {
      Some(_) => Ok(current),
      None => Err(Error::SpaceConflict(Box::new(current))),
    }
  }

  /// Delete a space the caller owns, with its bots; an organization's default space stays.
  ///
  /// # Errors
  /// Returns not found, forbidden, default space, or a database error.
  pub async fn delete_space(&self, identity: &Identity, organization_id: &str, space_id: &str) -> Result<()> {
    let (organization_id, space_id): (Uuid, Uuid) = (organization_id.named()?, space_id.named()?);
    let client = self.pool.get().await?;
    let user_id = self.user_id(&client, identity).await?;
    if self.space_role(&client, organization_id, space_id, user_id).await? != SpaceRole::Owner {
      return Err(Error::Forbidden);
    }
    DeleteSpace::builder()
      .id(space_id)
      .organization_id(organization_id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::DefaultSpace)?;
    Ok(())
  }

  pub(crate) async fn user_id(&self, client: &impl GenericClient, identity: &Identity) -> Result<Uuid> {
    let row = GetUserId::builder()
      .issuer(&identity.issuer)
      .subject(&identity.subject)
      .build()
      .query_opt(client)
      .await?;
    Ok(row.ok_or(Error::NotFound)?.id)
  }

  async fn organization_role(&self, client: &impl GenericClient, organization_id: Uuid, user_id: Uuid) -> Result<OrganizationRole> {
    let row = GetOrganizationRole::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_opt(client)
      .await?;
    Ok(row.ok_or(Error::NotFound)?.role.parse()?)
  }

  async fn space_role(&self, client: &impl GenericClient, organization_id: Uuid, space_id: Uuid, user_id: Uuid) -> Result<SpaceRole> {
    let row = GetSpaceRole::builder()
      .id(space_id)
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_opt(client)
      .await?;
    Ok(row.ok_or(Error::NotFound)?.role.parse()?)
  }

  pub(crate) async fn organization(&self, client: &impl GenericClient, user_id: Uuid, organization_id: Uuid) -> Result<Organization> {
    let id = organization_id.to_string();
    self
      .organizations_of(client, user_id)
      .await?
      .into_iter()
      .find(|organization| organization.id == id)
      .ok_or(Error::NotFound)
  }

  async fn space(&self, client: &impl GenericClient, user_id: Uuid, organization_id: Uuid, space_id: Uuid) -> Result<Space> {
    let id = space_id.to_string();
    self
      .organization(client, user_id, organization_id)
      .await?
      .spaces
      .into_iter()
      .find(|space| space.id == id)
      .ok_or(Error::NotFound)
  }

  /// Whether `role` manages its organization: owners and admins do.
  pub(crate) fn manages(role: OrganizationRole) -> bool {
    matches!(role, OrganizationRole::Owner | OrganizationRole::Admin)
  }

  /// The organizations a user belongs to, oldest first, each with the user's spaces in it and their members.
  ///
  /// # Errors
  /// Returns a database error or a stored role this version does not know.
  pub async fn organizations(&self, user_id: Uuid) -> Result<Vec<Organization>> {
    self.organizations_of(&self.pool.get().await?, user_id).await
  }

  /// The organizations a user belongs to, as [`Self::organizations`] lists them, read on `client`, each with whether the user's
  /// role manages it.
  pub(crate) async fn managed_organizations(&self, client: &impl GenericClient, user_id: Uuid) -> Result<Vec<ManagedOrganization>> {
    Ok(
      self
        .organizations_of(client, user_id)
        .await?
        .into_iter()
        .map(|organization| ManagedOrganization {
          can_manage: Self::manages(organization.role),
          organization,
        })
        .collect(),
    )
  }

  async fn organizations_of(&self, client: &impl GenericClient, user_id: Uuid) -> Result<Vec<Organization>> {
    let organizations = ListOrganizations::builder().user_id(user_id).build().query_many(client).await?;
    let mut members: HashMap<Uuid, Vec<Member>> = HashMap::new();
    for row in ListSpaceMembers::builder().user_id(user_id).build().query_many(client).await? {
      members.entry(row.space_id).or_default().push(Member {
        id: row.id.to_string(),
        name: row.name,
        email: row.email,
        picture: row.picture,
        role: row.role.parse()?,
      });
    }
    let mut spaces: HashMap<Uuid, Vec<Space>> = HashMap::new();
    for row in ListSpaces::builder().user_id(user_id).build().query_many(client).await? {
      spaces.entry(row.organization_id).or_default().push(Space {
        members: members.remove(&row.id).unwrap_or_default(),
        id: row.id.to_string(),
        organization_id: row.organization_id.to_string(),
        name: row.name,
        is_default: row.is_default,
        revision: u64::try_from(row.revision)?,
        role: row.role.parse()?,
      });
    }
    organizations
      .into_iter()
      .map(|row| {
        Ok(Organization {
          spaces: spaces.remove(&row.id).unwrap_or_default(),
          is_personal: row.personal_user_id == Some(user_id),
          revision: u64::try_from(row.revision)?,
          member_count: u32::try_from(row.member_count)?,
          role: row.role.parse()?,
          id: row.id.to_string(),
          name: row.name,
        })
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, uuid};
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

  async fn sign_in(database: &Database, subject: &str, name: &str) -> Uuid {
    database.engine.sign_in(&owner(subject), &profile(name)).await.expect("sign in")
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn identities_get_disjoint_tenancy(database: &mut Database) {
    let ada = sign_in(database, "ada", "Ada").await;
    let bob = sign_in(database, "bob", "Bob").await;
    assert_ne!(ada, bob);
    let tenancy = &database.engine.tenancy;

    let ada_orgs = tenancy.organizations(ada).await.expect("ada organizations");
    let bob_orgs = tenancy.organizations(bob).await.expect("bob organizations");
    assert_eq!(ada_orgs.len(), 1);
    assert_eq!(bob_orgs.len(), 1);
    assert_ne!(ada_orgs[0].id, bob_orgs[0].id);
    assert_ne!(ada_orgs[0].spaces[0].id, bob_orgs[0].spaces[0].id);
  }

  fn create(name: &str) -> Create {
    Create { name: name.into() }
  }

  fn rename(revision: u64, name: &str) -> Rename {
    Rename {
      revision,
      name: name.into(),
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn owners_manage_spaces_and_others_cannot(database: &mut Database) {
    let (ada, bob) = (owner("ada"), owner("bob"));
    let ada_id = sign_in(database, "ada", "Ada").await;
    sign_in(database, "bob", "Bob").await;
    let tenancy = &database.engine.tenancy;
    let organization = tenancy.organizations(ada_id).await.expect("organizations").remove(0);
    let default_space = organization.spaces[0].id.clone();

    let lab = tenancy
      .create_space(&ada, &organization.id, create("Lab"))
      .await
      .expect("create space");
    assert_eq!(
      (lab.name.as_str(), lab.is_default, lab.revision, lab.role),
      ("Lab", false, 0, SpaceRole::Owner)
    );
    assert!(matches!(
      tenancy.create_space(&bob, &organization.id, create("Intruder")).await,
      Err(Error::NotFound)
    ));

    let renamed = tenancy
      .rename_space(&ada, &organization.id, &lab.id, rename(0, "Lab 2"))
      .await
      .expect("rename");
    assert_eq!((renamed.name.as_str(), renamed.revision), ("Lab 2", 1));
    let stale = tenancy.rename_space(&ada, &organization.id, &lab.id, rename(0, "Stale")).await;
    assert!(matches!(&stale, Err(Error::SpaceConflict(space)) if space.name == "Lab 2" && space.revision == 1));
    assert!(matches!(
      tenancy.rename_space(&bob, &organization.id, &lab.id, rename(1, "Taken")).await,
      Err(Error::NotFound)
    ));

    assert!(matches!(
      tenancy.delete_space(&ada, &organization.id, &default_space).await,
      Err(Error::DefaultSpace)
    ));
    tenancy.delete_space(&ada, &organization.id, &lab.id).await.expect("delete space");
    let organizations = tenancy.organizations(ada_id).await.expect("organizations");
    assert_eq!(
      organizations[0].spaces.iter().map(|space| space.id.as_str()).collect::<Vec<_>>(),
      [default_space.as_str()]
    );
    let bots = database
      .pool
      .get()
      .await
      .expect("connection")
      .query_one("SELECT count(*) FROM bots WHERE space_id = $1", &[&uuid(&lab.id)])
      .await
      .expect("count bots");
    assert_eq!(bots.get::<_, i64>(0), 0, "a deleted space takes its bots with it");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn owners_manage_organizations_but_keep_their_personal_one(database: &mut Database) {
    let (ada, bob) = (owner("ada"), owner("bob"));
    let ada_id = sign_in(database, "ada", "Ada").await;
    sign_in(database, "bob", "Bob").await;
    let team = database
      .engine
      .create_organization(&ada, create("Northwind"))
      .await
      .expect("create organization");
    let tenancy = &database.engine.tenancy;
    let personal = tenancy.organizations(ada_id).await.expect("organizations").remove(0);

    assert!(!team.is_personal);
    assert_eq!((team.role, team.member_count, team.spaces.len()), (OrganizationRole::Owner, 1, 1));
    assert!(team.spaces[0].is_default);

    let renamed = tenancy
      .rename_organization(&ada, &team.id, rename(0, "Northwind Ltd"))
      .await
      .expect("rename");
    assert_eq!((renamed.name.as_str(), renamed.revision), ("Northwind Ltd", 1));
    assert!(matches!(
      tenancy.rename_organization(&ada, &team.id, rename(0, "Stale")).await,
      Err(Error::OrganizationConflict(_))
    ));
    assert!(matches!(
      tenancy.rename_organization(&bob, &team.id, rename(1, "Taken")).await,
      Err(Error::NotFound)
    ));

    assert!(matches!(
      tenancy.delete_organization(&ada, &personal.id).await,
      Err(Error::PersonalOrganization)
    ));
    tenancy.delete_organization(&ada, &team.id).await.expect("delete organization");
    let left = tenancy.organizations(ada_id).await.expect("organizations");
    assert_eq!(
      left.iter().map(|organization| organization.id.as_str()).collect::<Vec<_>>(),
      [personal.id.as_str()]
    );
  }
}
