use std::collections::HashMap;

use deadpool_postgres::{Client, Transaction};
use pairidaezad_storage::{
  DeleteOrganization, DeleteSpace, GetOrganizationRole, GetSpaceRole, GetUserId, InsertDefaultBot, InsertOrganization,
  InsertOrganizationMember, InsertSpace, InsertSpaceMember, ListOrganizations, ListSpaceMembers, ListSpaces, RenameOrganization,
  RenameSpace, UpsertUser,
};
use protocol::{Create, Member, Organization, OrganizationRole, Rename, Space, SpaceRole, User};
use uuid::Uuid;

use crate::{Error, Identity, Result, bots::default_bot};

/// Name of the space every organization starts with.
const DEFAULT_SPACE_NAME: &str = "Personal";

/// Users, organizations and spaces, using a caller-owned PostgreSQL connection.
#[derive(Debug)]
pub struct TenancyService<'a> {
  client: &'a mut Client,
}

impl<'a> TenancyService<'a> {
  /// Construct a tenancy service without accessing the database.
  pub fn new(client: &'a mut Client) -> Self {
    Self { client }
  }
}

/// Adds a space to an organization in `transaction`, owned by `user_id`; an organization's default space also gets the default bot.
async fn insert_space(transaction: &Transaction<'_>, organization_id: &str, user_id: &str, name: &str, is_default: bool) -> Result<String> {
  let space_id = InsertSpace::builder()
    .id(&Uuid::now_v7().to_string())
    .organization_id(organization_id)
    .name(name)
    .is_default(is_default)
    .build()
    .query_one(transaction)
    .await?
    .id;
  InsertSpaceMember::builder()
    .space_id(&space_id)
    .organization_id(organization_id)
    .user_id(user_id)
    .role("owner")
    .build()
    .query_one(transaction)
    .await?;
  if is_default {
    InsertDefaultBot::builder()
      .id(&Uuid::now_v7().to_string())
      .organization_id(organization_id)
      .space_id(&space_id)
      .created_by(user_id)
      .definition(&serde_json::to_value(default_bot())?)
      .build()
      .query_one(transaction)
      .await?;
  }
  Ok(space_id)
}

/// Makes `organization_id`, just inserted, owned by `user_id` with its default space.
async fn found_organization(transaction: &Transaction<'_>, organization_id: &str, user_id: &str) -> Result<()> {
  InsertOrganizationMember::builder()
    .organization_id(organization_id)
    .user_id(user_id)
    .role("owner")
    .build()
    .query_one(transaction)
    .await?;
  insert_space(transaction, organization_id, user_id, DEFAULT_SPACE_NAME, true).await?;
  Ok(())
}

impl TenancyService<'_> {
  /// Record a verified identity and give it, on first sight, a personal organization whose default space holds the default bot.
  ///
  /// Idempotent: later calls refresh the stored userinfo profile and create nothing else.
  ///
  /// # Errors
  /// Returns a database or serialization error.
  pub async fn ensure_user(&mut self, identity: &Identity, profile: &User) -> Result<String> {
    let transaction = self.client.transaction().await?;
    let user_id = UpsertUser::builder()
      .id(&Uuid::now_v7().to_string())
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
      .query_one(&transaction)
      .await?
      .id;
    let created = InsertOrganization::builder()
      .id(&Uuid::now_v7().to_string())
      .name(&profile.name)
      .personal_user_id(Some(user_id.as_str()))
      .build()
      .query_opt(&transaction)
      .await?;
    if let Some(organization) = created {
      found_organization(&transaction, &organization.id, &user_id).await?;
    }
    transaction.commit().await?;
    Ok(user_id)
  }

  /// Create an organization the caller owns, with its default space.
  ///
  /// # Errors
  /// Returns a missing user, database or serialization error.
  pub async fn create_organization(&mut self, identity: &Identity, request: Create) -> Result<Organization> {
    let user_id = self.user_id(identity).await?;
    let organization_id = Uuid::now_v7().to_string();
    let transaction = self.client.transaction().await?;
    InsertOrganization::builder()
      .id(&organization_id)
      .name(&request.name)
      .personal_user_id(None)
      .build()
      .query_one(&transaction)
      .await?;
    found_organization(&transaction, &organization_id, &user_id).await?;
    transaction.commit().await?;
    self.organization(&user_id, &organization_id).await
  }

  /// Rename an organization the caller owns or administers, at the revision they saw.
  ///
  /// # Errors
  /// Returns not found, forbidden, a conflict with the current organization, or a database error.
  pub async fn rename_organization(&self, identity: &Identity, organization_id: &str, request: Rename) -> Result<Organization> {
    let user_id = self.user_id(identity).await?;
    if !matches!(
      self.organization_role(organization_id, &user_id).await?,
      OrganizationRole::Owner | OrganizationRole::Admin
    ) {
      return Err(Error::Forbidden);
    }
    let renamed = RenameOrganization::builder()
      .name(&request.name)
      .id(organization_id)
      .revision(i64::try_from(request.revision)?)
      .build()
      .query_opt(&*self.client)
      .await?;
    let current = self.organization(&user_id, organization_id).await?;
    match renamed {
      Some(_) => Ok(current),
      None => Err(Error::OrganizationConflict(Box::new(current))),
    }
  }

  /// Delete an organization the caller owns, with its spaces and their bots; a personal organization stays.
  ///
  /// # Errors
  /// Returns not found, forbidden, personal organization, or a database error.
  pub async fn delete_organization(&self, identity: &Identity, organization_id: &str) -> Result<()> {
    let user_id = self.user_id(identity).await?;
    if self.organization_role(organization_id, &user_id).await? != OrganizationRole::Owner {
      return Err(Error::Forbidden);
    }
    DeleteOrganization::builder()
      .id(organization_id)
      .build()
      .query_opt(&*self.client)
      .await?
      .ok_or(Error::PersonalOrganization)?;
    Ok(())
  }

  /// Create a space the caller owns in an organization they are a full member of, with its default bot.
  ///
  /// # Errors
  /// Returns not found, forbidden, or a database or serialization error.
  pub async fn create_space(&mut self, identity: &Identity, organization_id: &str, request: Create) -> Result<Space> {
    let user_id = self.user_id(identity).await?;
    if self.organization_role(organization_id, &user_id).await? == OrganizationRole::Guest {
      return Err(Error::Forbidden);
    }
    let transaction = self.client.transaction().await?;
    let space_id = insert_space(&transaction, organization_id, &user_id, &request.name, false).await?;
    transaction.commit().await?;
    self.space(&user_id, organization_id, &space_id).await
  }

  /// Rename a space the caller owns, at the revision they saw.
  ///
  /// # Errors
  /// Returns not found, forbidden, a conflict with the current space, or a database error.
  pub async fn rename_space(&self, identity: &Identity, organization_id: &str, space_id: &str, request: Rename) -> Result<Space> {
    let user_id = self.user_id(identity).await?;
    if self.space_role(organization_id, space_id, &user_id).await? != SpaceRole::Owner {
      return Err(Error::Forbidden);
    }
    let renamed = RenameSpace::builder()
      .name(&request.name)
      .id(space_id)
      .organization_id(organization_id)
      .revision(i64::try_from(request.revision)?)
      .build()
      .query_opt(&*self.client)
      .await?;
    let current = self.space(&user_id, organization_id, space_id).await?;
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
    let user_id = self.user_id(identity).await?;
    if self.space_role(organization_id, space_id, &user_id).await? != SpaceRole::Owner {
      return Err(Error::Forbidden);
    }
    DeleteSpace::builder()
      .id(space_id)
      .organization_id(organization_id)
      .build()
      .query_opt(&*self.client)
      .await?
      .ok_or(Error::DefaultSpace)?;
    Ok(())
  }

  async fn user_id(&self, identity: &Identity) -> Result<String> {
    let row = GetUserId::builder()
      .issuer(&identity.issuer)
      .subject(&identity.subject)
      .build()
      .query_opt(&*self.client)
      .await?;
    Ok(row.ok_or(Error::NotFound)?.id)
  }

  async fn organization_role(&self, organization_id: &str, user_id: &str) -> Result<OrganizationRole> {
    let row = GetOrganizationRole::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_opt(&*self.client)
      .await?;
    organization_role(row.ok_or(Error::NotFound)?.role)
  }

  async fn space_role(&self, organization_id: &str, space_id: &str, user_id: &str) -> Result<SpaceRole> {
    let row = GetSpaceRole::builder()
      .id(space_id)
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_opt(&*self.client)
      .await?;
    space_role(row.ok_or(Error::NotFound)?.role)
  }

  async fn organization(&self, user_id: &str, organization_id: &str) -> Result<Organization> {
    self
      .organizations(user_id)
      .await?
      .into_iter()
      .find(|organization| organization.id == organization_id)
      .ok_or(Error::NotFound)
  }

  async fn space(&self, user_id: &str, organization_id: &str, space_id: &str) -> Result<Space> {
    self
      .organization(user_id, organization_id)
      .await?
      .spaces
      .into_iter()
      .find(|space| space.id == space_id)
      .ok_or(Error::NotFound)
  }

  /// The organizations a user belongs to, oldest first, each with the user's spaces in it and their members.
  ///
  /// # Errors
  /// Returns a database error or a stored role this version does not know.
  pub async fn organizations(&self, user_id: &str) -> Result<Vec<Organization>> {
    let organizations = ListOrganizations::builder()
      .user_id(user_id)
      .build()
      .query_many(&*self.client)
      .await?;
    let mut members: HashMap<String, Vec<Member>> = HashMap::new();
    for row in ListSpaceMembers::builder()
      .user_id(user_id)
      .build()
      .query_many(&*self.client)
      .await?
    {
      members.entry(row.space_id).or_default().push(Member {
        id: row.id,
        name: row.name,
        email: row.email,
        picture: row.picture,
        role: space_role(row.role)?,
      });
    }
    let mut spaces: HashMap<String, Vec<Space>> = HashMap::new();
    for row in ListSpaces::builder().user_id(user_id).build().query_many(&*self.client).await? {
      spaces.entry(row.organization_id.clone()).or_default().push(Space {
        members: members.remove(&row.id).unwrap_or_default(),
        id: row.id,
        organization_id: row.organization_id,
        name: row.name,
        is_default: row.is_default,
        revision: u64::try_from(row.revision)?,
        role: space_role(row.role)?,
      });
    }
    organizations
      .into_iter()
      .map(|row| {
        Ok(Organization {
          spaces: spaces.remove(&row.id).unwrap_or_default(),
          is_personal: row.personal_user_id.as_deref() == Some(user_id),
          revision: u64::try_from(row.revision)?,
          member_count: u32::try_from(row.member_count)?,
          role: organization_role(row.role)?,
          id: row.id,
          name: row.name,
        })
      })
      .collect()
  }
}

fn organization_role(role: String) -> Result<OrganizationRole> {
  match role.as_str() {
    "owner" => Ok(OrganizationRole::Owner),
    "admin" => Ok(OrganizationRole::Admin),
    "member" => Ok(OrganizationRole::Member),
    "guest" => Ok(OrganizationRole::Guest),
    _ => Err(Error::UnknownRole { role }),
  }
}

fn space_role(role: String) -> Result<SpaceRole> {
  match role.as_str() {
    "owner" => Ok(SpaceRole::Owner),
    "member" => Ok(SpaceRole::Member),
    _ => Err(Error::UnknownRole { role }),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::Database;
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
      let mut first_service = TenancyService::new(&mut first);
      let mut second_service = TenancyService::new(&mut second);
      let (a, b) = tokio::join!(
        first_service.ensure_user(&ada, &ada_profile),
        second_service.ensure_user(&ada, &ada_profile),
      );
      let user_id = a.expect("first sign-in");
      assert_eq!(b.expect("second sign-in"), user_id);
      user_id
    };

    let mut later = profile("Ada L");
    later.picture = Some("https://example.com/ada.png".into());
    later.locale = Some("en".into());
    let again = TenancyService::new(&mut first)
      .ensure_user(&ada, &later)
      .await
      .expect("later sign-in");
    assert_eq!(again, user_id);
    let stored = first
      .query_one("SELECT name, picture, locale FROM users WHERE id = $1", &[&user_id])
      .await
      .expect("stored profile");
    assert_eq!(stored.get::<_, String>(0), "Ada L");
    assert_eq!(stored.get::<_, Option<String>>(1).as_deref(), Some("https://example.com/ada.png"));
    assert_eq!(stored.get::<_, Option<String>>(2).as_deref(), Some("en"));

    let organizations = TenancyService::new(&mut first)
      .organizations(&user_id)
      .await
      .expect("organizations");
    assert_eq!(organizations.len(), 1);
    let organization = &organizations[0];
    assert_eq!(organization.name, "Ada");
    assert!(organization.is_personal);
    assert_eq!(organization.role, OrganizationRole::Owner);
    assert_eq!(organization.spaces.len(), 1);
    let space = &organization.spaces[0];
    assert_eq!(space.name, DEFAULT_SPACE_NAME);
    assert!(space.is_default);
    assert_eq!(space.role, SpaceRole::Owner);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn identities_get_disjoint_tenancy(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let mut service = TenancyService::new(&mut client);
    let ada = service.ensure_user(&owner("ada"), &profile("Ada")).await.expect("ada");
    let bob = service.ensure_user(&owner("bob"), &profile("Bob")).await.expect("bob");
    assert_ne!(ada, bob);

    let ada_orgs = service.organizations(&ada).await.expect("ada organizations");
    let bob_orgs = service.organizations(&bob).await.expect("bob organizations");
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
    let mut client = database.pool.get().await.expect("connection");
    let mut service = TenancyService::new(&mut client);
    let (ada, bob) = (owner("ada"), owner("bob"));
    let ada_id = service.ensure_user(&ada, &profile("Ada")).await.expect("ada");
    service.ensure_user(&bob, &profile("Bob")).await.expect("bob");
    let organization = service.organizations(&ada_id).await.expect("organizations").remove(0);
    let default_space = organization.spaces[0].id.clone();

    let lab = service
      .create_space(&ada, &organization.id, create("Lab"))
      .await
      .expect("create space");
    assert_eq!(
      (lab.name.as_str(), lab.is_default, lab.revision, lab.role),
      ("Lab", false, 0, SpaceRole::Owner)
    );
    assert!(matches!(
      service.create_space(&bob, &organization.id, create("Intruder")).await,
      Err(Error::NotFound)
    ));

    let renamed = service
      .rename_space(&ada, &organization.id, &lab.id, rename(0, "Lab 2"))
      .await
      .expect("rename");
    assert_eq!((renamed.name.as_str(), renamed.revision), ("Lab 2", 1));
    let stale = service.rename_space(&ada, &organization.id, &lab.id, rename(0, "Stale")).await;
    assert!(matches!(&stale, Err(Error::SpaceConflict(space)) if space.name == "Lab 2" && space.revision == 1));
    assert!(matches!(
      service.rename_space(&bob, &organization.id, &lab.id, rename(1, "Taken")).await,
      Err(Error::NotFound)
    ));

    assert!(matches!(
      service.delete_space(&ada, &organization.id, &default_space).await,
      Err(Error::DefaultSpace)
    ));
    service.delete_space(&ada, &organization.id, &lab.id).await.expect("delete space");
    let organizations = service.organizations(&ada_id).await.expect("organizations");
    assert_eq!(
      organizations[0].spaces.iter().map(|space| space.id.as_str()).collect::<Vec<_>>(),
      [default_space.as_str()]
    );
    let bots = client
      .query_one("SELECT count(*) FROM bots WHERE space_id = $1", &[&lab.id])
      .await
      .expect("count bots");
    assert_eq!(bots.get::<_, i64>(0), 0, "a deleted space takes its bots with it");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn owners_manage_organizations_but_keep_their_personal_one(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let mut service = TenancyService::new(&mut client);
    let (ada, bob) = (owner("ada"), owner("bob"));
    let ada_id = service.ensure_user(&ada, &profile("Ada")).await.expect("ada");
    service.ensure_user(&bob, &profile("Bob")).await.expect("bob");
    let personal = service.organizations(&ada_id).await.expect("organizations").remove(0);

    let team = service
      .create_organization(&ada, create("Northwind"))
      .await
      .expect("create organization");
    assert!(!team.is_personal);
    assert_eq!((team.role, team.member_count, team.spaces.len()), (OrganizationRole::Owner, 1, 1));
    assert!(team.spaces[0].is_default);

    let renamed = service
      .rename_organization(&ada, &team.id, rename(0, "Northwind Ltd"))
      .await
      .expect("rename");
    assert_eq!((renamed.name.as_str(), renamed.revision), ("Northwind Ltd", 1));
    assert!(matches!(
      service.rename_organization(&ada, &team.id, rename(0, "Stale")).await,
      Err(Error::OrganizationConflict(_))
    ));
    assert!(matches!(
      service.rename_organization(&bob, &team.id, rename(1, "Taken")).await,
      Err(Error::NotFound)
    ));

    assert!(matches!(
      service.delete_organization(&ada, &personal.id).await,
      Err(Error::PersonalOrganization)
    ));
    service.delete_organization(&ada, &team.id).await.expect("delete organization");
    let left = service.organizations(&ada_id).await.expect("organizations");
    assert_eq!(
      left.iter().map(|organization| organization.id.as_str()).collect::<Vec<_>>(),
      [personal.id.as_str()]
    );
  }
}
