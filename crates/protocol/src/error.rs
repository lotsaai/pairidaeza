use std::result::Result as StdResult;

use thiserror::Error;

/// A contract value was malformed.
#[derive(Debug, Error)]
pub enum Error {
  /// Text that names no organization role.
  #[error("{role:?} is not an organization role")]
  OrganizationRole {
    /// The rejected text.
    role: String,
  },
  /// Text that names no space role.
  #[error("{role:?} is not a space role")]
  SpaceRole {
    /// The rejected text.
    role: String,
  },
}

/// Contract result.
pub type Result<T, E = Error> = StdResult<T, E>;
