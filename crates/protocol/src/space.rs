//! HTTP representations of one space's members, invite links, policy, voice override and bots export (rakazo
//! `packages/contracts/src/spaces/space.ts`, `space-policy.ts` and `apps/api/src/bots/bot-export.ts`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

use crate::{INVITE_EMAIL_MAX, SpaceRole};

/// Open invite links one space holds at once (rakazo `MAX_OPEN_SPACE_INVITES`).
pub const SPACE_INVITES_OPEN_MAX: i64 = 20;

/// The most tools a space allows by name (rakazo `SPACE_ALLOWED_TOOLS_MAX`).
pub const SPACE_ALLOWED_TOOLS_MAX: u64 = 5000;

/// The most bots one export holds (rakazo `RAKAZO_BOTS_EXPORT_MAX`).
pub const BOTS_EXPORT_MAX: u64 = 1000;

/// Whether a space uses its own voice for the caller instead of their account's.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceVoice {
  /// The space uses its own voice for the caller.
  pub overridden: bool,
}

/// Someone in the space's organization who could be added to it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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

/// Someone who belongs to the space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
  pub role: SpaceRole,
  /// From outside the space's organization: they see only the spaces they were added to.
  pub guest: bool,
}

/// A space's people as the reader sees them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMembers {
  /// The space's name.
  pub space_name: String,
  /// Everyone in it, the owner first.
  pub members: Vec<SpaceMember>,
  /// The reader owns the space and may invite or remove people.
  pub can_manage: bool,
  /// For the owner: links made and not yet used or expired.
  pub open_invites: u32,
  /// For the owner: people in the organization not in the space yet; empty for anyone else.
  pub addable: Vec<SpacePerson>,
  /// For the owner: the space's organization, which someone invited from outside does not join.
  pub organization_name: Option<String>,
}

/// Someone in the organization to add to the space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddSpaceMember {
  /// Their user identifier.
  pub user_id: String,
}

/// A new invite link, for an address when one is given.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSpaceInvite {
  /// The address it is for.
  #[validate(email, length(max = INVITE_EMAIL_MAX))]
  pub email: Option<String>,
}

/// An invite link just made: shared by hand, since no email is sent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceInviteLink {
  /// The link that joins the space.
  pub url: String,
  /// When it stops working, RFC 3339.
  pub expires_at: String,
  /// Whether it was emailed; never here.
  pub emailed: bool,
}

/// What an invite link shows before joining.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceInvitePreview {
  /// The space it joins.
  pub space_id: String,
  /// Its name.
  pub space_name: String,
  /// Who made the link.
  pub inviter_name: String,
  /// The reader already belongs to the space.
  pub already_member: bool,
}

/// The space someone joined.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinedSpace {
  /// The space.
  pub space_id: String,
  /// Its organization.
  pub organization_id: String,
}

/// Where someone who left a space lands.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeftSpace {
  /// Their space to show now.
  pub active_space_id: String,
}

/// The model every bot in a space runs.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePolicyModel {
  /// Its provider.
  #[validate(length(min = 1, max = 100))]
  pub provider: String,
  /// Its model id.
  #[validate(length(min = 1, max = 300))]
  pub model_id: String,
}

/// The limits a space's owner sets for everyone in it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePolicy {
  /// Every bot runs this model; none leaves each bot its own.
  #[validate(nested)]
  pub model: Option<SpacePolicyModel>,
  /// Members who don't own the space may create bots in it.
  pub members_create_bots: bool,
  /// None allows every tool; otherwise runs use only these.
  #[validate(length(max = SPACE_ALLOWED_TOOLS_MAX), custom(function = tool_keys))]
  pub allowed_tools: Option<Vec<String>>,
}

/// What kind of tool a space allows.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum SpaceToolKind {
  /// An app, by its slug.
  App,
  /// One MCP server.
  Mcp,
  /// An installed capability.
  Capability,
}

/// A tool a space's owner can allow.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpacePolicyView {
  /// Every bot runs this model; none leaves each bot its own.
  pub model: Option<SpacePolicyModel>,
  /// Members who don't own the space may create bots in it.
  pub members_create_bots: bool,
  /// None allows every tool; otherwise runs use only these.
  pub allowed_tools: Option<Vec<String>>,
  /// The reader owns the space and may change the policy.
  pub can_edit: bool,
  /// For an owner, the tools they can see, plus any already allowed.
  pub tools: Vec<SpaceTool>,
}

/// The bots of a space to export.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportBots {
  /// Their identifiers.
  #[validate(length(min = 1, max = BOTS_EXPORT_MAX))]
  pub bot_ids: Vec<String>,
}

/// Each key is `app:`, `mcp:` or `capability:` then an id without spaces, at most 240 characters (rakazo `SpaceToolKeySchema`).
fn tool_keys(keys: &[String]) -> Result<(), ValidationError> {
  let valid = |key: &String| {
    key.len() <= 240
      && ["app:", "mcp:", "capability:"].iter().any(|kind| {
        key
          .strip_prefix(kind)
          .is_some_and(|id| !id.is_empty() && !id.chars().any(char::is_whitespace))
      })
  };
  if keys.iter().all(valid) {
    Ok(())
  } else {
    Err(ValidationError::new("tool_key"))
  }
}

/// The file name each bot's export gets in a zip of them, in order: one any system can save, never a folder, hidden file or device,
/// and none repeated however it is cased (rakazo `rakazoBotExportPaths`).
#[must_use]
pub fn bot_export_paths(names: &[String]) -> Vec<String> {
  const SUFFIX: &str = "-export.json";
  const NAME_MAX_BYTES: usize = 100;
  const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
    "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
  ];
  let mut taken = HashSet::new();
  names
    .iter()
    .map(|name| {
      let mut cleaned = String::new();
      let mut dashed = false;
      for character in name.to_lowercase().chars() {
        if character.is_whitespace() || character.is_control() || "\\/:*?\"<>|".contains(character) {
          if !dashed {
            cleaned.push('-');
          }
          dashed = true;
        } else {
          cleaned.push(character);
          dashed = false;
        }
      }
      let cleaned = cleaned.trim_start_matches(['.', '-']);
      let mut end = 0;
      for (index, character) in cleaned.char_indices() {
        let next = index + character.len_utf8();
        if next > NAME_MAX_BYTES {
          break;
        }
        end = next;
      }
      let cut = cleaned.get(..end).unwrap_or_default().trim_end_matches(['.', '-']);
      let cut = if cut.is_empty() { "bot" } else { cut };
      let stem = match cut.split_once('.') {
        Some((head, rest)) if DEVICES.contains(&head) => format!("{head}-bot.{rest}"),
        None if DEVICES.contains(&cut) => format!("{cut}-bot"),
        _ => cut.to_owned(),
      };
      let mut path = format!("{stem}{SUFFIX}");
      let mut copy = 2;
      while !taken.insert(path.clone()) {
        path = format!("{stem}-{copy}{SUFFIX}");
        copy += 1;
      }
      path
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn export_paths_are_safe_and_distinct() {
    let names = ["Chief of Staff", "chief of staff", "CON", "../.hidden", "a/b", ""].map(String::from);
    assert_eq!(
      bot_export_paths(&names),
      [
        "chief-of-staff-export.json",
        "chief-of-staff-2-export.json",
        "con-bot-export.json",
        "hidden-export.json",
        "a-b-export.json",
        "bot-export.json",
      ]
    );
  }

  #[test]
  fn tool_keys_need_a_kind_and_an_id() {
    tool_keys(&["app:gmail".into(), "mcp:01".into()]).unwrap();
    tool_keys(&["gmail".into()]).unwrap_err();
    tool_keys(&["app:".into()]).unwrap_err();
    tool_keys(&["app:has space".into()]).unwrap_err();
  }
}
