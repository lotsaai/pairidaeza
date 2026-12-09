use std::result::Result as StdResult;

use thiserror::Error;
use uuid::Error as UuidError;

/// A bot runtime value was malformed.
#[derive(Debug, Error)]
pub enum Error {
  /// A message identifier is not a UUID.
  #[error("{id:?} is not a UUID")]
  MessageIdSyntax {
    /// The rejected text.
    id: String,
    /// The parse failure.
    #[source]
    source: UuidError,
  },
  /// A message identifier is a UUID of another version than 7, so it does not sort by time.
  #[error("{id:?} is not a UUIDv7")]
  MessageIdVersion {
    /// The rejected text.
    id: String,
  },
  /// Text that names no message role.
  #[error("{role:?} is not a message role")]
  Role {
    /// The rejected text.
    role: String,
  },
}

/// Bot runtime result.
pub type Result<T, E = Error> = StdResult<T, E>;
