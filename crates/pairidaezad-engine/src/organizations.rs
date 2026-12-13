//! Organizations: who belongs to each and with what role, the invitations that bring people in, the email domains new members must
//! be on, the log of what people did to it, and the sites its bots sign in to with one shared session. Invitation tokens are kept as
//! their SHA-256, and sealed under the organization's keyring so its managers can copy a link again.

use std::collections::{BTreeMap, BTreeSet};

use deadpool_postgres::{GenericClient, Pool, Transaction};
use jiff::{SignedDuration, Timestamp};
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  ClaimInvitation, CountOtherInvitations, DeleteInvitationsOfMember, DeleteOrganizationInvitation, DeleteOrganizationLogin,
  DeleteOrganizationLoginGrants, DeleteOrganizationMember, GetAllowedDomains, GetInvitationByToken, GetInvitationByTokenRow,
  GetMemberByEmail, GetOrganizationMember, GetOrganizationRole, InsertAuditEvent, InsertAuditExportToken, InsertOrganizationLogin,
  InsertOrganizationLoginGrants, JoinOrganization, ListAuditEvents, ListOrganizationBots, ListOrganizationInvitations,
  ListOrganizationLogins, ListOrganizationMembers, LockOrganization, LockOrganizationLogin, RevokeOrganizationLoginSession,
  SetAllowedDomains, SetOrganizationMemberRole, TakeAuditExportToken, TransferOwnedSpaces, UpsertOrganizationInvitation,
};
use protocol::{
  ALLOWED_DOMAINS_MAX, AUDIT_PAGE_DEFAULT, AUDIT_PAGE_MAX, AllowedDomains, AuditActorType, AuditEvent, AuditEventPage, AuditOutcome,
  AuditQuery, CreateSharedLogin, ExportToken, InvitationLink, InvitationPreview, MemberRole, OrganizationInvitation, OrganizationMember,
  OrganizationMembers, OrganizationRole, PENDING_INVITATIONS_MAX, SetSharedLoginAgents, SharedLogin, SharedLoginAgent, SharedLoginSettings,
  allowed_domain, email_allowed, shared_login_origin,
};
use serde_json::{Value, json, to_vec};
use uuid::Uuid;

use crate::{
  Error, Identity, Result,
  accounts::{EXPORT_TOKEN_LIFETIME, digest, random_secret},
  ids::Named,
};

/// How long an invitation's link works (rakazo `ORGANIZATION_INVITATION_TTL_MS`).
const INVITATION_LIFETIME: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The sealed token of an invitation, as the authenticated data names it.
static INVITATION_TOKEN: FieldSpec = FieldSpec::new(EntityKind::from_static("organization_invitation"), FieldName::from_static("token"));

/// A sealed invitation token as its plaintext: its text.
type SealedToken = JsonEncoded<String>;

/// Where an invitation's token is stored, which is what it is sealed to: the invitation `id` of the organization.
struct InvitationRow {
  organization_id: String,
  id: String,
}

impl InvitationRow {
  fn new(organization_id: Uuid, id: Uuid) -> Self {
    Self {
      organization_id: organization_id.to_string(),
      id: id.to_string(),
    }
  }

  fn token(&self) -> Location<'_> {
    Location {
      keyring: Keyring::Organization(&self.organization_id),
      field: &INVITATION_TOKEN,
      row_id: &self.id,
      owner: &self.organization_id,
    }
  }
}

/// Something someone did to an organization, as its log records it.
pub(crate) struct AuditEntry<'a> {
  /// The organization.
  pub(crate) organization_id: Uuid,
  /// Who did it.
  pub(crate) actor_id: Uuid,
  /// A stable dotted name.
  pub(crate) action: &'a str,
  /// The kind of thing it changed.
  pub(crate) target_type: &'a str,
  /// What it changed.
  pub(crate) target_id: String,
  /// A name for what it changed.
  pub(crate) target_label: Option<&'a str>,
  /// Small, flat details: an object of strings, numbers and booleans.
  pub(crate) metadata: Value,
}

/// Records `entry` in its organization's log, in the unit of work of the change it records.
pub(crate) async fn record(client: &impl GenericClient, entry: AuditEntry<'_>) -> Result<()> {
  InsertAuditEvent::builder()
    .id(Uuid::now_v7())
    .organization_id(entry.organization_id)
    .actor_id(Some(entry.actor_id))
    .action(entry.action)
    .target_type(Some(entry.target_type))
    .target_id(Some(&entry.target_id))
    .target_label(entry.target_label)
    .metadata(&entry.metadata)
    .build()
    .query_one(client)
    .await?;
  Ok(())
}

/// An address as invitations store it (rakazo `normalizeEmail`).
fn normalized_email(email: &str) -> String {
  email.trim().to_lowercase()
}

/// The link that accepts an invitation, on the web app at `join_base`.
fn join_url(join_base: &str, token: &str) -> String {
  format!("{}/join/{token}", join_base.trim_end_matches('/'))
}

/// A stored metadata value as the log shows it: its text.
fn metadata_text(value: Value) -> Option<String> {
  match value {
    Value::String(text) => Some(text),
    Value::Null => None,
    other => Some(other.to_string()),
  }
}

/// The person who joined by an invitation, and where.
pub(crate) struct Joined {
  /// The organization they joined.
  pub(crate) organization_id: Uuid,
  /// Who they are.
  pub(crate) user_id: Uuid,
  /// The invitation they used.
  pub(crate) invitation_id: Uuid,
}

/// Each organization's members, invitations, allowed domains, activity log and shared logins.
#[derive(Clone, Debug)]
pub struct Organizations {
  pool: Pool,
  cipher: ContentCipher,
}

impl Organizations {
  /// The organizations in the database behind `pool`, sealing invitation tokens with `cipher`, without accessing either.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// The caller's user id and role in `organization_id`; not found for someone who does not belong to it or is a guest there.
  async fn member(client: &impl GenericClient, caller: &Identity, organization_id: Uuid) -> Result<(Uuid, OrganizationRole)> {
    let row = GetOrganizationMember::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .organization_id(organization_id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    match row.role.parse()? {
      OrganizationRole::Guest => Err(Error::NotFound),
      role => Ok((row.user_id, role)),
    }
  }

  /// The caller's user id when they own or administer `organization_id` (rakazo `requireManager`).
  async fn manager(client: &impl GenericClient, caller: &Identity, organization_id: Uuid) -> Result<Uuid> {
    match Self::member(client, caller, organization_id).await? {
      (_, OrganizationRole::Member) => Err(Error::Forbidden),
      (user_id, _) => Ok(user_id),
    }
  }

  /// Locks the organization for a change of its members, invitations or domains; answers its allowed domains.
  async fn lock(transaction: &Transaction<'_>, organization_id: Uuid) -> Result<Vec<String>> {
    Ok(
      LockOrganization::builder()
        .id(organization_id)
        .build()
        .query_opt(transaction)
        .await?
        .ok_or(Error::NotFound)?
        .allowed_domains,
    )
  }

  /// Everyone in the organization; for its owner and admins also its open invitations with their links on the web app at
  /// `join_base` (rakazo `listOrganizationMembers`).
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, or a cipher or database error.
  pub async fn members(&self, caller: &Identity, organization_id: &str, join_base: &str) -> Result<OrganizationMembers> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let (user_id, role) = Self::member(&client, caller, organization_id).await?;
    let can_manage = role != OrganizationRole::Member;
    let members = ListOrganizationMembers::builder()
      .organization_id(organization_id)
      .build()
      .query_many(&client)
      .await?
      .into_iter()
      .map(|row| {
        let role: OrganizationRole = row.role.parse()?;
        let manageable = can_manage && role != OrganizationRole::Owner && row.id != user_id;
        Ok(OrganizationMember {
          user_id: row.id.to_string(),
          name: row.name,
          email: row.email,
          image: row.picture,
          role,
          manageable,
          role_changeable: manageable,
        })
      })
      .collect::<Result<Vec<_>>>()?;
    let mut invitations = Vec::new();
    if can_manage {
      for row in ListOrganizationInvitations::builder()
        .organization_id(organization_id)
        .build()
        .query_many(&client)
        .await?
      {
        let token: SealedToken = self
          .cipher
          .open(&InvitationRow::new(organization_id, row.id).token(), row.token)
          .await?;
        invitations.push(OrganizationInvitation {
          id: row.id.to_string(),
          email: row.email,
          url: join_url(join_base, &token.0),
          expires_at: row.expires_at.to_string(),
        });
      }
    }
    let allowed_domains = GetAllowedDomains::builder()
      .id(organization_id)
      .build()
      .query_one(&client)
      .await?
      .allowed_domains;
    Ok(OrganizationMembers {
      members,
      invitations,
      can_manage,
      allowed_domains,
    })
  }

  /// Invites `email` to the organization as a member; inviting an address again replaces its invitation, whose link stops working.
  /// Answers the link on the web app at `join_base`: no email is sent (rakazo `createOrganizationInvitation`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, an already-member, domain or limit error, or a randomness,
  /// time, cipher or database error.
  pub async fn invite(&self, caller: &Identity, organization_id: &str, email: &str, join_base: &str) -> Result<InvitationLink> {
    let organization_id: Uuid = organization_id.named()?;
    let email = normalized_email(email);
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let allowed = Self::lock(&transaction, organization_id).await?;
    let user_id = Self::manager(&transaction, caller, organization_id).await?;
    if GetMemberByEmail::builder()
      .organization_id(organization_id)
      .email(&email)
      .build()
      .query_opt(&transaction)
      .await?
      .is_some()
    {
      return Err(Error::AlreadyMember);
    }
    if !email_allowed(&email, &allowed) {
      return Err(Error::DomainNotAllowed { invitee: false });
    }
    let open = CountOtherInvitations::builder()
      .organization_id(organization_id)
      .email(&email)
      .build()
      .query_one(&transaction)
      .await?
      .open;
    if open >= PENDING_INVITATIONS_MAX {
      return Err(Error::InvitationLimit);
    }
    let id = Uuid::now_v7();
    let token = random_secret()?;
    let sealed = self
      .cipher
      .seal(&InvitationRow::new(organization_id, id).token(), &SealedToken::new(token.clone()))
      .await?;
    UpsertOrganizationInvitation::builder()
      .id(id)
      .organization_id(organization_id)
      .email(&email)
      .inviter_id(user_id)
      .token_hash(&digest(&token))
      .token(&sealed)
      .expires_at(&Timestamp::now().checked_add(INVITATION_LIFETIME)?)
      .build()
      .query_one(&transaction)
      .await?;
    record(
      &transaction,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.invitation.created",
        target_type: "invitation",
        target_id: id.to_string(),
        target_label: None,
        metadata: json!({}),
      },
    )
    .await?;
    transaction.commit().await?;
    Ok(InvitationLink {
      url: join_url(join_base, &token),
    })
  }

  /// Cancels one of the organization's open invitations; one already gone changes nothing.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, or a database error.
  pub async fn cancel_invitation(&self, caller: &Identity, organization_id: &str, id: &str) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::lock(&transaction, organization_id).await?;
    let user_id = Self::manager(&transaction, caller, organization_id).await?;
    let cancelled = DeleteOrganizationInvitation::builder()
      .organization_id(organization_id)
      .id(id)
      .build()
      .query_many(&transaction)
      .await?;
    // Only an open invitation of this organization's is recorded as cancelled.
    if !cancelled.is_empty() {
      record(
        &transaction,
        AuditEntry {
          organization_id,
          actor_id: user_id,
          action: "organization.invitation.cancelled",
          target_type: "invitation",
          target_id: id.to_string(),
          target_label: None,
          metadata: json!({}),
        },
      )
      .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// The role of `member` in the organization, which must not be a guest's.
  async fn role_of(client: &impl GenericClient, organization_id: Uuid, member: Uuid) -> Result<OrganizationRole> {
    let row = GetOrganizationRole::builder()
      .organization_id(organization_id)
      .user_id(member)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    match row.role.parse()? {
      OrganizationRole::Guest => Err(Error::NotFound),
      role => Ok(role),
    }
  }

  /// Makes a member an admin or an admin a member; someone made a member leaves no invitation of theirs open (rakazo
  /// `setOrganizationMemberRole`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, not found for someone not in it, an owner error, or a
  /// database error.
  pub async fn set_role(&self, caller: &Identity, organization_id: &str, member: &str, role: MemberRole) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let member: Uuid = member.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::lock(&transaction, organization_id).await?;
    let user_id = Self::manager(&transaction, caller, organization_id).await?;
    if Self::role_of(&transaction, organization_id, member).await? == OrganizationRole::Owner {
      return Err(Error::OwnerUnchangeable);
    }
    SetOrganizationMemberRole::builder()
      .role(role.as_str())
      .organization_id(organization_id)
      .user_id(member)
      .build()
      .query_one(&transaction)
      .await?;
    if role == MemberRole::Member {
      DeleteInvitationsOfMember::builder()
        .organization_id(organization_id)
        .user_id(member)
        .to_them(false)
        .build()
        .query_many(&transaction)
        .await?;
    }
    record(
      &transaction,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.member.role_changed",
        target_type: "user",
        target_id: member.to_string(),
        target_label: Some(role.as_str()),
        metadata: json!({}),
      },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Removes someone from the organization: the spaces they own pass to the caller, their other space memberships end, and the
  /// invitations they sent or that were sent to them are cancelled (rakazo `revokeOrganizationMember`).
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it or removes themselves, not found for someone not in it, an
  /// owner error, or a database error.
  pub async fn remove_member(&self, caller: &Identity, organization_id: &str, member: &str) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let member: Uuid = member.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::lock(&transaction, organization_id).await?;
    let user_id = Self::manager(&transaction, caller, organization_id).await?;
    if member == user_id {
      return Err(Error::Forbidden);
    }
    if Self::role_of(&transaction, organization_id, member).await? == OrganizationRole::Owner {
      return Err(Error::OwnerUnchangeable);
    }
    TransferOwnedSpaces::builder()
      .to_user_id(user_id)
      .organization_id(organization_id)
      .from_user_id(member)
      .build()
      .query_many(&transaction)
      .await?;
    DeleteInvitationsOfMember::builder()
      .organization_id(organization_id)
      .user_id(member)
      .to_them(true)
      .build()
      .query_many(&transaction)
      .await?;
    DeleteOrganizationMember::builder()
      .organization_id(organization_id)
      .user_id(member)
      .build()
      .query_one(&transaction)
      .await?;
    record(
      &transaction,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.member.removed",
        target_type: "user",
        target_id: member.to_string(),
        target_label: None,
        metadata: json!({}),
      },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
  }

  /// Changes the allowed domains from what they are now, under the organization's lock; a real change is recorded.
  async fn change_domains(&self, caller: &Identity, organization_id: &str, domain: String, add: bool) -> Result<AllowedDomains> {
    let organization_id: Uuid = organization_id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let mut domains = Self::lock(&transaction, organization_id).await?;
    let user_id = Self::manager(&transaction, caller, organization_id).await?;
    let present = domains.contains(&domain);
    if add == present {
      return Ok(AllowedDomains { allowed_domains: domains });
    }
    if add {
      if domains.len() >= ALLOWED_DOMAINS_MAX {
        return Err(Error::InvalidDomain { too_many: true });
      }
      domains.push(domain.clone());
    } else {
      domains.retain(|allowed| *allowed != domain);
    }
    SetAllowedDomains::builder()
      .allowed_domains(&domains)
      .id(organization_id)
      .build()
      .query_one(&transaction)
      .await?;
    record(
      &transaction,
      AuditEntry {
        organization_id,
        actor_id: user_id,
        action: "organization.allowed_domains.updated",
        target_type: "organization",
        target_id: organization_id.to_string(),
        target_label: None,
        metadata: json!({ "operation": if add { "add" } else { "remove" }, "domain": domain, "domains": domains.len() }),
      },
    )
    .await?;
    transaction.commit().await?;
    Ok(AllowedDomains { allowed_domains: domains })
  }

  /// Limits who may be invited from now on to addresses on `domain` too; adding one twice changes nothing. People who already
  /// belong stay.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, an invalid domain error, or a database error.
  pub async fn add_domain(&self, caller: &Identity, organization_id: &str, domain: &str) -> Result<AllowedDomains> {
    let domain = allowed_domain(domain).ok_or(Error::InvalidDomain { too_many: false })?;
    self.change_domains(caller, organization_id, domain, true).await
  }

  /// Stops allowing `domain`; removing the last lets anyone be invited again.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, or a database error.
  pub async fn remove_domain(&self, caller: &Identity, organization_id: &str, domain: &str) -> Result<AllowedDomains> {
    // A stored value that would not pass today's rules can still be removed.
    let domain = allowed_domain(domain).unwrap_or_else(|| domain.trim().to_lowercase());
    self.change_domains(caller, organization_id, domain, false).await
  }

  /// The open invitation `token` finds, for the signed-in invitee on an allowed domain only (rakazo `findInvitation`).
  async fn invitation(client: &impl GenericClient, caller: &Identity, token: &str) -> Result<GetInvitationByTokenRow> {
    let row = GetInvitationByToken::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .token_hash(&digest(token))
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::InvitationNotFound)?;
    if normalized_email(&row.caller_email) != row.email {
      return Err(Error::InvitationEmail);
    }
    if !email_allowed(&row.caller_email, &row.allowed_domains) {
      return Err(Error::DomainNotAllowed { invitee: true });
    }
    Ok(row)
  }

  /// What an invitation's link shows its invitee: the organization and who invited them.
  ///
  /// # Errors
  /// Returns an invitation, address or domain error, or a database error.
  pub async fn preview(&self, caller: &Identity, token: &str) -> Result<InvitationPreview> {
    let client = self.pool.get().await?;
    let row = Self::invitation(&client, caller, token).await?;
    Ok(InvitationPreview {
      organization_name: row.organization_name,
      inviter_name: row.inviter_name,
    })
  }

  /// Uses an invitation in `transaction`, making the caller a member: claiming it and adding them commit together, so it is used at
  /// most once; a guest becomes a member and keeps their spaces.
  pub(crate) async fn join(&self, transaction: &Transaction<'_>, caller: &Identity, token: &str) -> Result<Joined> {
    let row = Self::invitation(transaction, caller, token).await?;
    // The allowed domains checked are still the organization's while this join commits.
    let allowed = Self::lock(transaction, row.organization_id).await?;
    if !email_allowed(&row.caller_email, &allowed) {
      return Err(Error::DomainNotAllowed { invitee: true });
    }
    ClaimInvitation::builder()
      .id(row.id)
      .build()
      .query_opt(transaction)
      .await?
      .ok_or(Error::InvitationNotFound)?;
    JoinOrganization::builder()
      .organization_id(row.organization_id)
      .user_id(row.caller_id)
      .build()
      .query_opt(transaction)
      .await?
      .ok_or(Error::AlreadyMember)?;
    Ok(Joined {
      organization_id: row.organization_id,
      user_id: row.caller_id,
      invitation_id: row.id,
    })
  }

  /// One page of the activity log, newest first: owners and admins read everyone's events, members only their own (rakazo
  /// `auditLogScope`).
  async fn page(
    client: &impl GenericClient,
    organization_id: Uuid,
    actor: Option<Uuid>,
    before: Option<Uuid>,
    size: u32,
  ) -> Result<Vec<AuditEvent>> {
    ListAuditEvents::builder()
      .organization_id(organization_id)
      .actor_id(actor)
      .before(before)
      .page_size(i64::from(size))
      .build()
      .query_many(client)
      .await?
      .into_iter()
      .map(|row| {
        let metadata = match row.metadata {
          Value::Object(fields) => fields
            .into_iter()
            .filter_map(|(key, value)| metadata_text(value).map(|text| (key, text)))
            .collect(),
          _ => BTreeMap::new(),
        };
        Ok(AuditEvent {
          id: row.id.to_string(),
          created_at: row.created_at.to_string(),
          organization_id: organization_id.to_string(),
          actor_type: AuditActorType::User,
          actor_id: row.actor_id.map(|id| id.to_string()),
          actor_label: Some(row.actor_label).filter(|label| !label.is_empty()),
          action: row.action,
          target_type: row.target_type,
          target_id: row.target_id,
          target_label: row.target_label,
          outcome: AuditOutcome::Success,
          metadata,
        })
      })
      .collect()
  }

  /// Whose events `role` reads: everyone's for owners and admins, only their own for members.
  const fn scope(user_id: Uuid, role: OrganizationRole) -> Option<Uuid> {
    match role {
      OrganizationRole::Member | OrganizationRole::Guest => Some(user_id),
      OrganizationRole::Owner | OrganizationRole::Admin => None,
    }
  }

  /// One page of the organization's activity log, newest first, after the event `query.cursor` names.
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, an invalid relationship for a cursor that is no event id, or a
  /// database error.
  pub async fn audit_events(&self, caller: &Identity, organization_id: &str, query: &AuditQuery) -> Result<AuditEventPage> {
    let organization_id: Uuid = organization_id.named()?;
    let before: Option<Uuid> = query.cursor.as_deref().map(|cursor| cursor.related()).transpose()?;
    let size = query.limit.unwrap_or(AUDIT_PAGE_DEFAULT).min(AUDIT_PAGE_MAX);
    let client = self.pool.get().await?;
    let (user_id, role) = Self::member(&client, caller, organization_id).await?;
    let mut events = Self::page(&client, organization_id, Self::scope(user_id, role), before, size + 1).await?;
    let more = events.len() > usize::try_from(size)?;
    events.truncate(usize::try_from(size)?);
    let next_cursor = more.then(|| events.last().map(|event| event.id.clone())).flatten();
    Ok(AuditEventPage { events, next_cursor })
  }

  /// A token that downloads the organization's activity log once, within a few minutes; only its hash is kept.
  ///
  /// # Errors
  /// Returns not found for someone who does not belong to it, or a randomness, time or database error.
  pub async fn audit_export_token(&self, caller: &Identity, organization_id: &str) -> Result<ExportToken> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    let (user_id, _) = Self::member(&client, caller, organization_id).await?;
    let token = random_secret()?;
    InsertAuditExportToken::builder()
      .token_hash(&digest(&token))
      .user_id(user_id)
      .organization_id(organization_id)
      .expires_at(&Timestamp::now().checked_add(EXPORT_TOKEN_LIFETIME)?)
      .build()
      .query_one(&client)
      .await?;
    Ok(ExportToken { token })
  }

  /// Uses an export token: records the export, then answers the log its person may read as JSON Lines, newest first (rakazo
  /// `GET /api/audit-events/export`).
  ///
  /// # Errors
  /// Returns not found for a token that expired, was used or was never made, or whose person left the organization, or a database
  /// or serialization error.
  pub async fn export_audit_log(&self, token: &str) -> Result<Vec<u8>> {
    let client = self.pool.get().await?;
    let row = TakeAuditExportToken::builder()
      .token_hash(&digest(token))
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    let scope = Self::scope(row.user_id, row.role.parse()?);
    record(
      &client,
      AuditEntry {
        organization_id: row.organization_id,
        actor_id: row.user_id,
        action: "audit_log.exported",
        target_type: "organization",
        target_id: row.organization_id.to_string(),
        target_label: None,
        metadata: json!({}),
      },
    )
    .await?;
    let mut lines = Vec::new();
    let mut before = None;
    loop {
      let events = Self::page(&client, row.organization_id, scope, before, AUDIT_PAGE_MAX).await?;
      for event in &events {
        lines.extend(to_vec(event)?);
        lines.push(b'\n');
      }
      if events.len() < usize::try_from(AUDIT_PAGE_MAX)? {
        return Ok(lines);
      }
      before = events.last().map(|event| event.id.as_str().related()).transpose()?;
    }
  }

  /// The organization's shared logins.
  async fn logins(client: &impl GenericClient, organization_id: Uuid) -> Result<Vec<SharedLogin>> {
    Ok(
      ListOrganizationLogins::builder()
        .organization_id(organization_id)
        .build()
        .query_many(client)
        .await?
        .into_iter()
        .map(|row| SharedLogin {
          id: row.id.to_string(),
          name: row.name,
          origin: row.origin,
          bot_ids: row.bot_ids.iter().map(Uuid::to_string).collect(),
          has_session: row.has_session,
        })
        .collect(),
    )
  }

  /// One of the organization's shared logins.
  async fn login(client: &impl GenericClient, organization_id: Uuid, id: Uuid) -> Result<SharedLogin> {
    let id = id.to_string();
    Self::logins(client, organization_id)
      .await?
      .into_iter()
      .find(|login| login.id == id)
      .ok_or(Error::NotFound)
  }

  /// Allows the bots `bot_ids` of the organization to use the login, refusing any not in it.
  async fn grant(transaction: &Transaction<'_>, organization_id: Uuid, login_id: Uuid, bot_ids: &[String]) -> Result<()> {
    let wanted = bot_ids.iter().map(|id| id.as_str().related()).collect::<Result<BTreeSet<Uuid>>>()?;
    let wanted: Vec<Uuid> = wanted.into_iter().collect();
    let granted = InsertOrganizationLoginGrants::builder()
      .login_id(login_id)
      .organization_id(organization_id)
      .bot_ids(&wanted)
      .build()
      .query_many(transaction)
      .await?;
    if granted.len() == wanted.len() {
      Ok(())
    } else {
      Err(Error::SharedLoginAgents)
    }
  }

  /// The organization's shared logins page, for its owner and admins (rakazo `organizations.vault.settings`). No protected browser
  /// signs in here, so sign-in is unavailable.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, or a database error.
  pub async fn shared_logins(&self, caller: &Identity, organization_id: &str) -> Result<SharedLoginSettings> {
    let organization_id: Uuid = organization_id.named()?;
    let client = self.pool.get().await?;
    Self::manager(&client, caller, organization_id).await?;
    let agents = ListOrganizationBots::builder()
      .organization_id(organization_id)
      .build()
      .query_many(&client)
      .await?
      .into_iter()
      .map(|row| SharedLoginAgent {
        id: row.id.to_string(),
        name: row.name,
      })
      .collect();
    Ok(SharedLoginSettings {
      sign_in_available: false,
      agents,
      logins: Self::logins(&client, organization_id).await?,
    })
  }

  /// Adds a shared login for the organization's bots `request.bot_ids`.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, an origin or agents error, or a database error.
  pub async fn create_shared_login(&self, caller: &Identity, organization_id: &str, request: &CreateSharedLogin) -> Result<SharedLogin> {
    let organization_id: Uuid = organization_id.named()?;
    let origin = shared_login_origin(&request.origin).ok_or(Error::SharedLoginOrigin)?;
    let name = request.name.trim();
    if name.is_empty() {
      return Err(Error::InvalidRelationship);
    }
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::manager(&transaction, caller, organization_id).await?;
    let id = Uuid::now_v7();
    InsertOrganizationLogin::builder()
      .id(id)
      .organization_id(organization_id)
      .name(name)
      .origin(&origin)
      .build()
      .query_one(&transaction)
      .await?;
    Self::grant(&transaction, organization_id, id, &request.bot_ids).await?;
    let login = Self::login(&transaction, organization_id, id).await?;
    transaction.commit().await?;
    Ok(login)
  }

  /// Chooses the bots allowed to use a shared login, refusing the change when another editor changed them since
  /// `request.expected_bot_ids` was read.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, not found for a login not of it, an agents or access
  /// changed error, or a database error.
  pub async fn set_shared_login_agents(
    &self,
    caller: &Identity,
    organization_id: &str,
    id: &str,
    request: &SetSharedLoginAgents,
  ) -> Result<SharedLogin> {
    let organization_id: Uuid = organization_id.named()?;
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::manager(&transaction, caller, organization_id).await?;
    LockOrganizationLogin::builder()
      .organization_id(organization_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    if let Some(expected) = &request.expected_bot_ids {
      let current = Self::login(&transaction, organization_id, id).await?.bot_ids;
      let expected: BTreeSet<&String> = expected.iter().collect();
      if current.len() != expected.len() || current.iter().any(|bot| !expected.contains(bot)) {
        return Err(Error::SharedLoginAccessChanged);
      }
    }
    DeleteOrganizationLoginGrants::builder()
      .login_id(id)
      .build()
      .query_many(&transaction)
      .await?;
    Self::grant(&transaction, organization_id, id, &request.bot_ids).await?;
    let login = Self::login(&transaction, organization_id, id).await?;
    transaction.commit().await?;
    Ok(login)
  }

  /// Forgets a shared login's saved session.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, not found for a login not of it, or a database error.
  pub async fn revoke_shared_login_session(&self, caller: &Identity, organization_id: &str, id: &str) -> Result<SharedLogin> {
    let organization_id: Uuid = organization_id.named()?;
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::manager(&transaction, caller, organization_id).await?;
    RevokeOrganizationLoginSession::builder()
      .organization_id(organization_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    let login = Self::login(&transaction, organization_id, id).await?;
    transaction.commit().await?;
    Ok(login)
  }

  /// Deletes a shared login with its session.
  ///
  /// # Errors
  /// Returns not found or forbidden for a caller who does not manage it, not found for a login not of it, or a database error.
  pub async fn delete_shared_login(&self, caller: &Identity, organization_id: &str, id: &str) -> Result<()> {
    let organization_id: Uuid = organization_id.named()?;
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    Self::manager(&transaction, caller, organization_id).await?;
    DeleteOrganizationLogin::builder()
      .organization_id(organization_id)
      .id(id)
      .build()
      .query_opt(&transaction)
      .await?
      .ok_or(Error::NotFound)?;
    transaction.commit().await?;
    Ok(())
  }
}
