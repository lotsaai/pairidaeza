use std::result::Result as StdResult;

use kms_aead::errors::KmsAeadError;
use kms_aead_keyring::KeyringError;
use thiserror::Error;

/// Failure to seal or open a value, or to maintain the keyrings that hold the data keys.
#[derive(Debug, Error)]
pub enum Error {
  /// A keyring could not be opened, created or written, or a value could not be sealed.
  #[error(transparent)]
  Keyring(#[from] KeyringError),
  /// The key provider failed to wrap or unwrap a data key, or a stored data key is malformed.
  #[error(transparent)]
  Kms(#[from] KmsAeadError),
  /// A stored value did not open: it was altered, it sits in another row or owner than it was sealed for, or its key is gone.
  #[error("opening the value of row {row_id}")]
  Open {
    /// The row the value was read from.
    row_id: String,
    /// The failure.
    #[source]
    source: KeyringError,
  },
}

/// Sealing, opening and keyring result.
pub type Result<T, E = Error> = StdResult<T, E>;
