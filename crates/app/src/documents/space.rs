//! What one space's routes answer: its members, an invite link, its policy, whether a setting is its own, and a bots export token.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::from_str;

use super::{models::ModelRoles, workspace::MemberRole};

/// Someone who belongs to the space.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMember {
  /// Their user identifier.
  pub user_id: String,
  /// Their name.
  pub name: String,
  /// Their email address.
  pub email: String,
  /// Their profile picture, when they have one.
  pub image: Option<String>,
  /// What they are in the space.
  pub role: MemberRole,
  /// From outside the space's organization.
  pub guest: bool,
}

/// Someone in the organization who could be added.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePerson {
  /// Their user identifier.
  pub user_id: String,
  /// Their name.
  pub name: String,
  /// Their email address.
  pub email: String,
  /// Their profile picture, when they have one.
  pub image: Option<String>,
}

/// A space's people as the reader sees them.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMembers {
  /// The space's name.
  pub space_name: String,
  /// Everyone in it, the owner first.
  pub members: Vec<SpaceMember>,
  /// The reader owns it.
  pub can_manage: bool,
  /// Links made and not yet used.
  pub open_invites: u32,
  /// People in the organization not in it yet.
  pub addable: Vec<SpacePerson>,
  /// The space's organization, for its owner.
  pub organization_name: Option<String>,
}

/// An invite link just made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceInviteLink {
  /// The link.
  pub url: String,
  /// When it stops working.
  pub expires_at: String,
  /// Whether it was emailed.
  pub emailed: bool,
}

/// What an invite link shows before joining.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceInvitePreview {
  /// The space.
  pub space_id: String,
  /// Its name.
  pub space_name: String,
  /// Who made the link.
  pub inviter_name: String,
  /// The reader already belongs.
  pub already_member: bool,
}

/// The space someone joined.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinedSpace {
  /// The space.
  pub space_id: String,
  /// Its organization.
  pub organization_id: String,
}

/// Where someone who left lands.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeftSpace {
  /// Their space to show now.
  pub active_space_id: String,
}

/// The model every bot in a space runs.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePolicyModel {
  /// Its provider.
  pub provider: String,
  /// Its model id.
  pub model_id: String,
}

/// What kind of tool a space allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpaceToolKind {
  /// An app.
  App,
  /// One MCP server.
  Mcp,
  /// An installed capability.
  Capability,
}

/// A tool a space's owner can allow.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceTool {
  /// `kind:id`.
  pub key: String,
  /// Its kind.
  pub kind: SpaceToolKind,
  /// Its name.
  pub name: String,
}

/// A space's policy as a member reads it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePolicyView {
  /// Every bot runs this model.
  pub model: Option<SpacePolicyModel>,
  /// Members may create bots.
  pub members_create_bots: bool,
  /// None allows every tool.
  pub allowed_tools: Option<Vec<String>>,
  /// The reader may change it.
  pub can_edit: bool,
  /// The tools the owner can allow.
  pub tools: Vec<SpaceTool>,
}

/// Whether a space uses its own copy of one setting for the reader.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceOverride {
  /// The space uses its own copy.
  pub overridden: bool,
}

/// A space's own model roles for the reader, and whether it uses them.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceModels {
  /// The space uses its own models.
  pub overridden: bool,
  /// Its own choices.
  pub roles: ModelRoles,
  /// Whether the model its own main role runs reads images; absent when it runs none or that cannot be told.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sees_images: Option<bool>,
}

/// Decodes what a space's routes answer.
#[module]
pub struct SpaceDecoder;

#[module]
impl SpaceDecoder {
  /// The space's people.
  pub fn members(text: String) -> Result<SpaceMembers, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// An invite link just made.
  pub fn invite_link(text: String) -> Result<SpaceInviteLink, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// What an invite link shows.
  pub fn invite_preview(text: String) -> Result<SpaceInvitePreview, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The space joined.
  pub fn joined(text: String) -> Result<JoinedSpace, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// Where someone who left lands.
  pub fn left(text: String) -> Result<LeftSpace, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The space's policy.
  pub fn policy(text: String) -> Result<SpacePolicyView, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// Whether the space uses its own approvals, vault or voice.
  pub fn override_state(text: String) -> Result<SpaceOverride, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The space's own models.
  pub fn models(text: String) -> Result<SpaceModels, String> {
    from_str(&text).map_err(|e| e.to_string())
  }
}
