//! HTTP representations of an organization's members, invitations, allowed domains, activity log and shared logins (rakazo
//! `packages/contracts/src/spaces/organization.ts`, `account/audit-events.ts` and `integrations/organization-vault.ts`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

use crate::{OrganizationRole, other_site_origin};

/// Email domains one organization may limit its new members to (rakazo `MAX_ORGANIZATION_ALLOWED_DOMAINS`).
pub const ALLOWED_DOMAINS_MAX: usize = 20;

/// The longest allowed domain (rakazo `MAX_DOMAIN_LENGTH`).
const DOMAIN_MAX: usize = 200;

/// Invitations one organization holds open at once (rakazo `MAX_PENDING_INVITATIONS`).
pub const PENDING_INVITATIONS_MAX: i64 = 50;

/// The longest address an invitation goes to.
pub const INVITE_EMAIL_MAX: u64 = 254;

/// The most events one page of the activity log holds (rakazo `AuditEventListInputSchema.limit`).
pub const AUDIT_PAGE_MAX: u32 = 500;

/// The events a page holds when the reader does not say (rakazo `AuditEventListInputSchema.limit` default).
pub const AUDIT_PAGE_DEFAULT: u32 = 100;

/// The most bots a shared login is granted to (rakazo `botIds` max).
pub const SHARED_LOGIN_BOTS_MAX: u64 = 100;

/// Someone in the organization, as the reader may act on them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationMember {
  /// Their user identifier.
  pub user_id: String,
  /// Their name.
  pub name: String,
  /// Their email address.
  pub email: String,
  /// Their profile picture, when they have one.
  pub image: Option<String>,
  /// What they are in the organization.
  pub role: OrganizationRole,
  /// The reader may remove them: never the owner or the reader.
  pub manageable: bool,
  /// The reader may make them an admin or a member.
  pub role_changeable: bool,
}

/// An invitation not yet accepted.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationInvitation {
  /// The invitation's identifier.
  pub id: String,
  /// The address it is for.
  pub email: String,
  /// The link that accepts it, for sharing by hand.
  pub url: String,
  /// When it stops working.
  pub expires_at: String,
}

/// An organization's people as the reader sees them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationMembers {
  /// Everyone but guests: the owner, then admins, then members.
  pub members: Vec<OrganizationMember>,
  /// Invitations not yet accepted; empty for someone who cannot manage members.
  pub invitations: Vec<OrganizationInvitation>,
  /// The owner and admins invite, change roles and remove people.
  pub can_manage: bool,
  /// Email domains new members must be on; empty lets anyone in.
  pub allowed_domains: Vec<String>,
}

/// An address to invite.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteMember {
  /// The address.
  #[validate(email, length(max = INVITE_EMAIL_MAX))]
  pub email: String,
}

/// An invitation just made: the link to share, since no email is sent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitationLink {
  /// The link that accepts it.
  pub url: String,
}

/// The role a manager gives someone: the owner's never changes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MemberRole {
  /// Manages members with the owner.
  Admin,
  /// Everyone else.
  Member,
}

impl MemberRole {
  /// The role as stored.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
    match self {
      Self::Admin => "admin",
      Self::Member => "member",
    }
  }
}

/// A member's new role.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetMemberRole {
  /// The role.
  pub role: MemberRole,
}

/// One email domain to allow or stop allowing.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowedDomain {
  /// The domain, with or without a leading `@`.
  #[validate(length(min = 1, max = 256))]
  pub domain: String,
}

/// The domains an organization limits new members to.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowedDomains {
  /// The domains; empty lets anyone in.
  pub allowed_domains: Vec<String>,
}

/// What an invitation's link shows its invitee before they join.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitationPreview {
  /// The organization it invites to.
  pub organization_name: String,
  /// Who sent it.
  pub inviter_name: String,
}

/// Where someone who just joined lands: the space of their own they got.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinedOrganization {
  /// The organization joined.
  pub organization_id: String,
  /// Their own space in it.
  pub space_id: String,
}

/// Who did something recorded in the log.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum AuditActorType {
  /// A person.
  User,
  /// A bot.
  Bot,
  /// The server itself.
  System,
}

/// How something recorded in the log ended.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum AuditOutcome {
  /// It happened.
  Success,
  /// It failed.
  Failure,
  /// It was refused.
  Denied,
}

/// One thing someone did to the organization.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEvent {
  /// The event's identifier, which orders the log.
  pub id: String,
  /// When it happened.
  pub created_at: String,
  /// The organization it happened to.
  pub organization_id: String,
  /// What did it.
  pub actor_type: AuditActorType,
  /// Who did it, when they are known.
  pub actor_id: Option<String>,
  /// Their name, while they have an account.
  pub actor_label: Option<String>,
  /// A stable dotted name such as `organization.member.removed`.
  pub action: String,
  /// The kind of thing it changed.
  pub target_type: Option<String>,
  /// What it changed.
  pub target_id: Option<String>,
  /// A name for what it changed.
  pub target_label: Option<String>,
  /// How it ended.
  pub outcome: AuditOutcome,
  /// Small, flat, content-free details.
  pub metadata: BTreeMap<String, String>,
}

/// One page of the log, newest first.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEventPage {
  /// The events.
  pub events: Vec<AuditEvent>,
  /// The cursor of the next page; none on the last.
  pub next_cursor: Option<String>,
}

/// Which page of the log to read.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, IntoParams, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
  /// The id of the last event of the previous page; the page starts just after it.
  #[validate(length(max = 128))]
  pub cursor: Option<String>,
  /// How many events the page holds, 100 when not given.
  #[validate(range(min = 1, max = AUDIT_PAGE_MAX))]
  pub limit: Option<u32>,
}

/// A site an organization's bots sign in to with one shared session.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedLogin {
  /// The login's identifier.
  pub id: String,
  /// Its name.
  pub name: String,
  /// The site's origin.
  pub origin: String,
  /// The bots allowed to use it.
  pub bot_ids: Vec<String>,
  /// A signed-in session is saved.
  pub has_session: bool,
}

/// A bot a shared login can be granted to.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedLoginAgent {
  /// The bot's identifier.
  pub id: String,
  /// Its name.
  pub name: String,
}

/// An organization's shared logins page.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedLoginSettings {
  /// The server can sign in to a site for the organization.
  pub sign_in_available: bool,
  /// The organization's bots, by name.
  pub agents: Vec<SharedLoginAgent>,
  /// The logins, by name.
  pub logins: Vec<SharedLogin>,
}

/// A new shared login.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSharedLogin {
  /// The site, an HTTPS address on port 443.
  #[validate(length(max = 2048))]
  pub origin: String,
  /// Its name.
  #[validate(length(min = 1, max = 100))]
  pub name: String,
  /// The bots allowed to use it.
  #[validate(length(max = SHARED_LOGIN_BOTS_MAX))]
  pub bot_ids: Vec<String>,
}

/// The bots allowed to use a shared login, from those the editor saw.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSharedLoginAgents {
  /// The bots.
  #[validate(length(max = SHARED_LOGIN_BOTS_MAX))]
  pub bot_ids: Vec<String>,
  /// The bots the editor saw allowed; another set allowed now refuses the change.
  #[validate(length(max = SHARED_LOGIN_BOTS_MAX))]
  pub expected_bot_ids: Option<Vec<String>>,
}

/// A domain as an organization stores it: lowercase, one leading `@` dropped, or none for anything that is not a plain host name with
/// a dot (rakazo `normalizeAllowedDomain`).
#[must_use]
pub fn allowed_domain(raw: &str) -> Option<String> {
  let trimmed = raw.trim().to_lowercase();
  let domain = trimmed.strip_prefix('@').unwrap_or(&trimmed);
  let label = |label: &str| {
    (1..=63).contains(&label.len())
      && label
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
      && !label.starts_with('-')
      && !label.ends_with('-')
  };
  (!domain.is_empty() && domain.len() <= DOMAIN_MAX && domain.contains('.') && domain.split('.').all(label)).then(|| domain.to_owned())
}

/// Whether `email` may join under `allowed`: any address when the list is empty, else one whose whole domain is listed (rakazo
/// `emailMatchesAllowedDomains`).
#[must_use]
pub fn email_allowed(email: &str, allowed: &[String]) -> bool {
  if allowed.is_empty() {
    return true;
  }
  let email = email.trim().to_lowercase();
  match email.split_once('@') {
    Some((local, domain)) if !local.is_empty() && !domain.is_empty() && !domain.contains('@') => {
      allowed.iter().any(|allowed| allowed == domain)
    }
    _ => false,
  }
}

/// The origin a shared login is saved under: an HTTPS site on port 443 without credentials (rakazo `OrganizationLoginOrigin`).
#[must_use]
pub fn shared_login_origin(site: &str) -> Option<String> {
  let site = site.trim();
  let url = Url::parse(site).ok()?;
  (url.scheme() == "https" && url.port().is_none()).then(|| other_site_origin(site))?
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn domains_are_plain_host_names() {
    assert_eq!(allowed_domain(" @Example.COM "), Some("example.com".to_owned()));
    for refused in [
      "example",
      "*.example.com",
      "https://example.com",
      "example.com/x",
      "-a.com",
      "a..com",
      "@@a.com",
    ] {
      assert_eq!(allowed_domain(refused), None, "{refused}");
    }
  }

  #[test]
  fn only_a_whole_listed_domain_matches() {
    let allowed = vec!["example.com".to_owned()];
    assert!(email_allowed("Ada@Example.com", &allowed));
    assert!(!email_allowed("ada@sub.example.com", &allowed));
    assert!(!email_allowed("ada@example.com.evil", &allowed));
    assert!(!email_allowed("@example.com", &allowed));
    assert!(email_allowed("anyone@anywhere.org", &[]));
  }
}
