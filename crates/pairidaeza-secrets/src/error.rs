use std::result::Result as StdResult;

use kms_aead::errors::KmsAeadError;
use secret_vault::errors::SecretVaultError;
use thiserror::Error;

/// Failure to read a secret or to set up a key provider.
#[derive(Debug, Error)]
pub enum Error {
  /// A secrets source failed, or held no secret with a required name.
  #[error(transparent)]
  Source(#[from] SecretVaultError),
  /// A key provider could not be built, or a master key is malformed.
  #[error(transparent)]
  Kms(#[from] KmsAeadError),
  /// A secrets source answered without a secret it was asked for.
  #[error("the secrets source returned no secret named {name:?}")]
  MissingSecret {
    /// The secret's name.
    name: String,
  },
  /// Text names no known key provider.
  #[error("unknown key provider {provider:?}; expected `local` or `transit`")]
  UnknownKeyProvider {
    /// The text.
    provider: String,
  },
  /// The local key provider was configured without a master key.
  #[error("the local key provider needs at least one master key version")]
  NoMasterKeys,
}

/// Secrets and key provider result.
pub type Result<T, E = Error> = StdResult<T, E>;
