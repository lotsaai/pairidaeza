//! One space's people, the single-use links that bring people into it, and the limits its owner sets for everyone in it (rakazo
//! `space-members.ts`, `space-invites.ts` and `space-policy.ts`). Invite tokens are kept only as their SHA-256.

use deadpool_postgres::{GenericClient, Pool, Transaction};
use jiff::{SignedDuration, Timestamp};
use pairidaezad_storage::{
  AddSpaceMember as AddSpaceMemberQuery, ClaimSpaceInvitation, CountOpenSpaceInvitations, DeleteIdleGuest, DeleteOpenSpaceInvitations,
  DeleteSpacePolicy, GetDeploymentModel, GetLandingSpace, GetOrganizationName, GetSpaceCaller, GetSpaceCallerRow, GetSpaceInvitation,
  GetSpaceInvitationRow, GetSpacePolicy, InsertSpaceInvitation, JoinOrganizationAsGuest, JoinSpace, ListAddableMembers,
  ListSpaceMemberViews, RemoveSpaceMember, UpsertSpacePolicy,
};
use protocol::{
  JoinedSpace, LeftSpace, SPACE_INVITES_OPEN_MAX, SpaceInviteLink, SpaceInvitePreview, SpaceMember, SpaceMembers, SpacePerson, SpacePolicy,
  SpacePolicyModel, SpacePolicyView, SpaceRole,
};
use uuid::Uuid;

use crate::{
  Error, Identity, Result,
  accounts::{digest, random_secret},
  ids::Named,
};

/// How long an invite link works (rakazo `SPACE_INVITE_TTL_MS`).
const INVITE_LIFETIME: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The link that joins a space, on the web app at `join_base`.
fn invite_url(join_base: &str, token: &str) -> String {
  format!("{}/invite/{token}", join_base.trim_end_matches('/'))
}

/// A space without a policy row: none of its limits (rakazo `NO_SPACE_POLICY`).
const NO_POLICY: SpacePolicy = SpacePolicy {
  model: None,
  members_create_bots: true,
  allowed_tools: None,
};

/// Each space's members, invite links and policy.
#[derive(Clone, Debug)]
pub struct Spaces {
  pool: Pool,
}

impl Spaces {
  /// The spaces in the database behind `pool`, without accessing it.
  pub(crate) fn new(pool: Pool) -> Self {
    Self { pool }
  }

  /// The caller's place in `space_id`, held until `client`'s transaction ends; not found for someone who does not belong to it.
  async fn caller(client: &impl GenericClient, caller: &Identity, space_id: Uuid) -> Result<GetSpaceCallerRow> {
    GetSpaceCaller::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(space_id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)
  }

  /// The caller's place when they own the space; forbidden for another member.
  async fn owner(client: &impl GenericClient, caller: &Identity, space_id: Uuid) -> Result<GetSpaceCallerRow> {
    let row = Self::caller(client, caller, space_id).await?;
    match row.role.parse()? {
      SpaceRole::Owner => Ok(row),
      SpaceRole::Member => Err(Error::Forbidden),
    }
  }

  /// Everyone in the space; for its owner also its open links and who in its organization could be added (rakazo `listSpaceMembers`).
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, or a database error.
  pub async fn members(&self, caller: &Identity, space_id: &str) -> Result<SpaceMembers> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let me = Self::caller(&transaction, caller, space_id).await?;
    let members = ListSpaceMemberViews::builder()
      .space_id(space_id)
      .build()
      .query_many(&transaction)
      .await?
      .into_iter()
      .map(|row| {
        Ok(SpaceMember {
          user_id: row.id.to_string(),
          name: row.name,
          email: row.email,
          image: row.picture,
          role: row.role.parse()?,
          guest: row.guest,
        })
      })
      .collect::<Result<Vec<_>>>()?;
    let can_manage = me.role.parse::<SpaceRole>()? == SpaceRole::Owner;
    if !can_manage {
      return Ok(SpaceMembers {
        space_name: me.space_name,
        members,
        can_manage,
        open_invites: 0,
        addable: Vec::new(),
        organization_name: None,
      });
    }
    let open = CountOpenSpaceInvitations::builder()
      .space_id(space_id)
      .build()
      .query_one(&transaction)
      .await?
      .open;
    // Only a full member of the organization sees who else is in it.
    let addable = if me.organization_role == "guest" {
      Vec::new()
    } else {
      ListAddableMembers::builder()
        .organization_id(me.organization_id)
        .space_id(space_id)
        .build()
        .query_many(&transaction)
        .await?
        .into_iter()
        .map(|row| SpacePerson {
          user_id: row.id.to_string(),
          name: row.name,
          email: row.email,
          image: row.picture,
        })
        .collect()
    };
    let organization_name = GetOrganizationName::builder()
      .id(me.organization_id)
      .build()
      .query_one(&transaction)
      .await?
      .name;
    transaction.commit().await?;
    Ok(SpaceMembers {
      space_name: me.space_name,
      members,
      can_manage,
      open_invites: u32::try_from(open)?,
      addable,
      organization_name: Some(organization_name),
    })
  }

  /// Adds someone already a full member of the space's organization; one who already belongs changes nothing (rakazo
  /// `addSpaceMember`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not own the space, not found for someone outside its organization, or a
  /// database error.
  pub async fn add_member(&self, caller: &Identity, space_id: &str, user_id: &str) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let user_id: Uuid = user_id.related()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let me = Self::owner(&transaction, caller, space_id).await?;
    if me.organization_role == "guest" {
      return Err(Error::Forbidden);
    }
    let added = AddSpaceMemberQuery::builder()
      .space_id(space_id)
      .organization_id(me.organization_id)
      .user_id(user_id)
      .build()
      .query_opt(&transaction)
      .await?;
    if added.is_none() && !Self::belongs(&transaction, space_id, user_id).await? {
      return Err(Error::NotFound);
    }
    transaction.commit().await?;
    Ok(())
  }

  async fn belongs(client: &impl GenericClient, space_id: Uuid, user_id: Uuid) -> Result<bool> {
    Ok(
      ListSpaceMemberViews::builder()
        .space_id(space_id)
        .build()
        .query_many(client)
        .await?
        .iter()
        .any(|row| row.id == user_id),
    )
  }

  /// Ends `user_id`'s membership of the space in `transaction`; a guest left in none of the organization's spaces stops being one.
  async fn depart(transaction: &Transaction<'_>, space_id: Uuid, organization_id: Uuid, user_id: Uuid) -> Result<()> {
    RemoveSpaceMember::builder()
      .space_id(space_id)
      .user_id(user_id)
      .build()
      .query_opt(transaction)
      .await?
      .ok_or(Error::SpaceOwner)?;
    DeleteIdleGuest::builder()
      .organization_id(organization_id)
      .user_id(user_id)
      .build()
      .query_many(transaction)
      .await?;
    Ok(())
  }

  /// Removes someone from the space; never its owner (rakazo `removeSpaceMember`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not own the space, not found for someone not in it, an owner error, or a
  /// database error.
  pub async fn remove_member(&self, caller: &Identity, space_id: &str, user_id: &str) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let user_id: Uuid = user_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let me = Self::owner(&transaction, caller, space_id).await?;
    if user_id == me.user_id {
      return Err(Error::SpaceOwner);
    }
    if !Self::belongs(&transaction, space_id, user_id).await? {
      return Err(Error::NotFound);
    }
    Self::depart(&transaction, space_id, me.organization_id, user_id).await?;
    transaction.commit().await?;
    Ok(())
  }

  /// The caller leaves the space; its owner deletes it instead. Answers the space they land in (rakazo `leaveSpace`).
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, an owner error, or a database error.
  pub async fn leave(&self, caller: &Identity, space_id: &str) -> Result<LeftSpace> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let me = Self::caller(&transaction, caller, space_id).await?;
    Self::depart(&transaction, space_id, me.organization_id, me.user_id).await?;
    let landing = GetLandingSpace::builder()
      .user_id(me.user_id)
      .build()
      .query_one(&transaction)
      .await?
      .id;
    transaction.commit().await?;
    Ok(LeftSpace {
      active_space_id: landing.to_string(),
    })
  }

  /// A new single-use link into the space on the web app at `join_base`; no email is sent, so it is shared by hand (rakazo
  /// `createSpaceInvite`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not own the space, a limit error, or a randomness, time or database error.
  pub async fn invite(&self, caller: &Identity, space_id: &str, join_base: &str) -> Result<SpaceInviteLink> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let me = Self::owner(&transaction, caller, space_id).await?;
    // An owner whose removal from the organization made them a guest invites nobody.
    if me.organization_role == "guest" {
      return Err(Error::Forbidden);
    }
    let open = CountOpenSpaceInvitations::builder()
      .space_id(space_id)
      .build()
      .query_one(&transaction)
      .await?
      .open;
    if open >= SPACE_INVITES_OPEN_MAX {
      return Err(Error::SpaceInviteLimit);
    }
    let token = random_secret()?;
    let expires_at = Timestamp::now().checked_add(INVITE_LIFETIME)?;
    InsertSpaceInvitation::builder()
      .id(Uuid::now_v7())
      .space_id(space_id)
      .inviter_id(me.user_id)
      .token_hash(&digest(&token))
      .expires_at(&expires_at)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(SpaceInviteLink {
      url: invite_url(join_base, &token),
      expires_at: expires_at.to_string(),
      emailed: false,
    })
  }

  /// Every unused link into the space stops working (rakazo `cancelSpaceInvites`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not own the space, or a database error.
  pub async fn cancel_invites(&self, caller: &Identity, space_id: &str) -> Result<()> {
    let space_id: Uuid = space_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::owner(&transaction, caller, space_id).await?;
    DeleteOpenSpaceInvitations::builder()
      .space_id(space_id)
      .build()
      .query_many(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// The link `token` finds: an open one, or one the caller used while they still belong (rakazo `findInvite`).
  async fn invitation(client: &impl GenericClient, caller: &Identity, token: &str) -> Result<GetSpaceInvitationRow> {
    let row = GetSpaceInvitation::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .token_hash(&digest(token))
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::InvitationNotFound)?;
    let used_by_self = row.accepted_by == Some(row.caller_id) && row.already_member;
    if row.open == Some(true) || used_by_self {
      Ok(row)
    } else {
      Err(Error::InvitationNotFound)
    }
  }

  /// What a link shows before joining.
  ///
  /// # Errors
  /// Returns an invitation error, or a database error.
  pub async fn preview(&self, caller: &Identity, token: &str) -> Result<SpaceInvitePreview> {
    let row = Self::invitation(&self.pool.get().await?, caller, token).await?;
    Ok(SpaceInvitePreview {
      space_id: row.space_id.to_string(),
      space_name: row.space_name,
      inviter_name: row.inviter_name,
      already_member: row.already_member,
    })
  }

  /// Joins the space a link points at: claiming it and the membership commit together, so it is used at most once; someone from
  /// outside the organization becomes its guest. Opening a link to a space the caller already belongs to leaves it unused (rakazo
  /// `acceptSpaceInvite`).
  ///
  /// # Errors
  /// Returns an invitation error, or a database error.
  pub async fn accept(&self, caller: &Identity, token: &str) -> Result<JoinedSpace> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let row = Self::invitation(&transaction, caller, token).await?;
    let joined = JoinedSpace {
      space_id: row.space_id.to_string(),
      organization_id: row.organization_id.to_string(),
    };
    if row.already_member {
      return Ok(joined);
    }
    ClaimSpaceInvitation::builder()
      .id(row.id)
      .user_id(Some(row.caller_id))
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::InvitationNotFound)?;
    JoinOrganizationAsGuest::builder()
      .organization_id(row.organization_id)
      .user_id(row.caller_id)
      .build()
      .query_many(&transaction)
      .await?;
    JoinSpace::builder()
      .space_id(row.space_id)
      .organization_id(row.organization_id)
      .user_id(row.caller_id)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Ok(joined)
  }

  /// The space's policy as stored; none of its limits without a row.
  async fn stored_policy(client: &impl GenericClient, space_id: Uuid) -> Result<SpacePolicy> {
    let Some(row) = GetSpacePolicy::builder().space_id(space_id).build().query_opt(client).await? else {
      return Ok(NO_POLICY);
    };
    Ok(SpacePolicy {
      model: row
        .model_provider
        .zip(row.model_id)
        .map(|(provider, model_id)| SpacePolicyModel { provider, model_id }),
      members_create_bots: row.members_create_bots,
      allowed_tools: row.restrict_tools.then_some(row.allowed_tools),
    })
  }

  fn view(policy: SpacePolicy, can_edit: bool) -> SpacePolicyView {
    SpacePolicyView {
      model: policy.model,
      members_create_bots: policy.members_create_bots,
      // For an owner, the tools they can see plus those already allowed: no tool connections exist here, so none are listed.
      tools: Vec::new(),
      allowed_tools: policy.allowed_tools,
      can_edit,
    }
  }

  /// The space's policy; anyone in it reads it.
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, or a database error.
  pub async fn policy(&self, caller: &Identity, space_id: &str) -> Result<SpacePolicyView> {
    let space_id: Uuid = space_id.named()?;
    let client = self.pool.get().await?;
    let me = Self::caller(&client, caller, space_id).await?;
    let can_edit = me.role.parse::<SpaceRole>()? == SpaceRole::Owner;
    Ok(Self::view(Self::stored_policy(&client, space_id).await?, can_edit))
  }

  /// Replaces the space's whole policy; saving no limits removes it, as if the space never had one (rakazo `saveSpacePolicy`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not own the space, or a database error.
  pub async fn save_policy(&self, caller: &Identity, space_id: &str, policy: SpacePolicy) -> Result<SpacePolicyView> {
    let space_id: Uuid = space_id.named()?;
    let mut next = policy;
    if let Some(tools) = &mut next.allowed_tools {
      tools.sort();
      tools.dedup();
    }
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::owner(&transaction, caller, space_id).await?;
    // A newly chosen model must be one the deployment runs for any member, so no member's run needs a connection of their own; one
    // already chosen stays (rakazo `lockableSpacePolicy`, apps/api/src/spaces/space-policy.ts:40-63).
    if let Some(model) = &next.model {
      let current = Self::stored_policy(&transaction, space_id).await?.model;
      if current.as_ref() != Some(model) {
        let deployment = GetDeploymentModel::builder().build().query_opt(&transaction).await?;
        if !deployment.is_some_and(|row| row.provider == model.provider && row.model_id == model.model_id) {
          return Err(Error::ModelNotLockable);
        }
      }
    }
    if next == NO_POLICY {
      DeleteSpacePolicy::builder()
        .space_id(space_id)
        .build()
        .query_many(&transaction)
        .await?;
    } else {
      UpsertSpacePolicy::builder()
        .space_id(space_id)
        .model_provider(next.model.as_ref().map(|model| model.provider.as_str()))
        .model_id(next.model.as_ref().map(|model| model.model_id.as_str()))
        .members_create_bots(next.members_create_bots)
        .restrict_tools(next.allowed_tools.is_some())
        .allowed_tools(next.allowed_tools.as_deref().unwrap_or_default())
        .build()
        .query_one(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(Self::view(next, true))
  }
}
