//! What the organization routes answer: its members and invitations, an invitation link, its activity log and its shared logins.

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::from_str;

use super::workspace::OrganizationRole;

/// Someone in the organization, as the reader may act on them.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
  /// The reader may remove them.
  pub manageable: bool,
  /// The reader may make them an admin or a member.
  pub role_changeable: bool,
}

/// An invitation not yet accepted.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationInvitation {
  /// The invitation's identifier.
  pub id: String,
  /// The address it is for.
  pub email: String,
  /// The link that accepts it.
  pub url: String,
  /// When it stops working.
  pub expires_at: String,
}

/// An organization's people as the reader sees them.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationMembers {
  /// Everyone but guests: the owner, then admins, then members.
  pub members: Vec<OrganizationMember>,
  /// Invitations not yet accepted; empty for someone who cannot manage members.
  pub invitations: Vec<OrganizationInvitation>,
  /// The reader invites, changes roles and removes people.
  pub can_manage: bool,
  /// Email domains new members must be on; empty lets anyone in.
  pub allowed_domains: Vec<String>,
}

/// An invitation just made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitationLink {
  /// The link that accepts it.
  pub url: String,
}

/// What an invitation's link shows its invitee.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitationPreview {
  /// The organization it invites to.
  pub organization_name: String,
  /// Who sent it.
  pub inviter_name: String,
}

/// Where someone who just joined lands.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinedOrganization {
  /// The organization joined.
  pub organization_id: String,
  /// Their own space in it.
  pub space_id: String,
}

/// Who did something the log records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditActorType {
  /// A person.
  User,
  /// A bot.
  Bot,
  /// The server itself.
  System,
}

/// How something the log records ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEvent {
  /// The event's identifier.
  pub id: String,
  /// When it happened.
  pub created_at: String,
  /// The organization it happened to.
  pub organization_id: String,
  /// What did it.
  pub actor_type: AuditActorType,
  /// Who did it.
  pub actor_id: Option<String>,
  /// Their name.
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
  /// Small, flat details.
  pub metadata: BTreeMap<String, String>,
}

/// One page of the log, newest first.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEventPage {
  /// The events.
  pub events: Vec<AuditEvent>,
  /// The cursor of the next page; none on the last.
  pub next_cursor: Option<String>,
}

/// A site the organization's bots sign in to with one shared session.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedLoginAgent {
  /// The bot's identifier.
  pub id: String,
  /// Its name.
  pub name: String,
}

/// The organization's shared logins page.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedLoginSettings {
  /// The server can sign in to a site for the organization.
  pub sign_in_available: bool,
  /// The organization's bots.
  pub agents: Vec<SharedLoginAgent>,
  /// The logins.
  pub logins: Vec<SharedLogin>,
}

/// Decodes what the organization routes answer.
#[module]
pub struct OrganizationDecoder;

#[module]
impl OrganizationDecoder {
  /// The organization's people.
  pub fn members(text: String) -> Result<OrganizationMembers, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// An invitation just made.
  pub fn invitation_link(text: String) -> Result<InvitationLink, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// One page of the activity log.
  pub fn audit_events(text: String) -> Result<AuditEventPage, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// What an invitation's link shows.
  pub fn invitation_preview(text: String) -> Result<InvitationPreview, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// Where someone who just joined lands.
  pub fn joined(text: String) -> Result<JoinedOrganization, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The shared logins page.
  pub fn shared_logins(text: String) -> Result<SharedLoginSettings, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// A shared login just made.
  pub fn shared_login(text: String) -> Result<SharedLogin, String> {
    from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::OrganizationDecoder;

  #[test]
  fn an_events_metadata_is_text_and_an_unknown_outcome_is_refused() {
    let event = r#"{"id":"e","createdAt":"t","organizationId":"o","actorType":"user","actorId":null,"actorLabel":null,
      "action":"organization.renamed","targetType":null,"targetId":null,"targetLabel":null,"outcome":"OUTCOME",
      "metadata":{"domain":"example.com"}}"#;
    let page = OrganizationDecoder::audit_events(format!(
      r#"{{"events":[{}],"nextCursor":null}}"#,
      event.replace("OUTCOME", "success")
    ))
    .unwrap();
    assert_eq!(page.events[0].metadata["domain"], "example.com");
    OrganizationDecoder::audit_events(format!(r#"{{"events":[{}],"nextCursor":null}}"#, event.replace("OUTCOME", "maybe"))).unwrap_err();
  }
}
