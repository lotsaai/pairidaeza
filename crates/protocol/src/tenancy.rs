//! HTTP representations of the organizations and spaces a user belongs to.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::Error;

/// What a person is in an organization.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum OrganizationRole {
  /// Owns the organization.
  Owner,
  /// Manages members and settings.
  Admin,
  /// Full member.
  Member,
  /// Joined through one shared space; holds no seat and sees only the spaces they belong to.
  Guest,
}

impl FromStr for OrganizationRole {
  type Err = Error;

  fn from_str(role: &str) -> Result<Self, Error> {
    match role {
      "owner" => Ok(Self::Owner),
      "admin" => Ok(Self::Admin),
      "member" => Ok(Self::Member),
      "guest" => Ok(Self::Guest),
      _ => Err(Error::OrganizationRole { role: role.to_owned() }),
    }
  }
}

/// What a person is in a space.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum SpaceRole {
  /// Owns the space.
  Owner,
  /// Belongs to the space.
  Member,
}

impl FromStr for SpaceRole {
  type Err = Error;

  fn from_str(role: &str) -> Result<Self, Error> {
    match role {
      "owner" => Ok(Self::Owner),
      "member" => Ok(Self::Member),
      _ => Err(Error::SpaceRole { role: role.to_owned() }),
    }
  }
}

/// A person who belongs to a space, as their identity provider last described them.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Member {
  /// User identifier.
  pub id: String,
  /// Display name.
  pub name: String,
  /// Email address.
  pub email: String,
  /// Profile picture URL, when the identity provider supplies one.
  pub picture: Option<String>,
  /// Their role in the space.
  pub role: SpaceRole,
}

/// A space the user belongs to.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Space {
  /// Space identifier.
  pub id: String,
  /// The organization the space belongs to.
  pub organization_id: String,
  /// Display name.
  pub name: String,
  /// The organization's default space.
  pub is_default: bool,
  /// The revision a rename must name.
  pub revision: u64,
  /// The user's role in the space.
  pub role: SpaceRole,
  /// Everyone who belongs to the space, the user included, in the order they joined.
  pub members: Vec<Member>,
}

/// An organization the user belongs to, with the spaces of it they belong to.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Organization {
  /// Organization identifier.
  pub id: String,
  /// Display name.
  pub name: String,
  /// The user's own organization, created at their first sign-in.
  pub is_personal: bool,
  /// The revision a rename must name.
  pub revision: u64,
  /// How many people belong to the organization, guests included.
  pub member_count: u32,
  /// The user's role in the organization.
  pub role: OrganizationRole,
  /// The spaces of this organization the user belongs to, oldest first.
  pub spaces: Vec<Space>,
}

/// A new organization or space: only its name.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Create {
  /// Display name, trimmed.
  #[validate(length(min = 1, max = 60))]
  pub name: String,
}

/// A new name for an organization or space, at the revision the caller last saw.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rename {
  /// The revision being replaced.
  pub revision: u64,
  /// Display name, trimmed.
  #[validate(length(min = 1, max = 60))]
  pub name: String,
}

impl Create {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

impl Rename {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}
