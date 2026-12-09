use std::result::Result as StdResult;

use lindera::error::LinderaError;
use pairidaeza_cipher::Error as CipherError;
use thiserror::Error;
use tokio::task::JoinError;
use tokio_postgres::Error as PostgresError;

/// Failure to load the analyzer, to analyze text, or to look terms up in a space's index.
#[derive(Debug, Error)]
pub enum Error {
  /// Lindera failed to load an embedded dictionary, or to split a Japanese or Korean span into words.
  #[error(transparent)]
  Morphology(#[from] LinderaError),
  /// The analysis running off the async runtime panicked or was cancelled.
  #[error(transparent)]
  Analysis(#[from] JoinError),
  /// A beacon could not be computed, or a keyring could not be opened. Boxed: the cipher's error is large, and every error that
  /// carries this one would grow with it.
  #[error(transparent)]
  Cipher(Box<CipherError>),
  /// A PostgreSQL query failed.
  #[error(transparent)]
  Postgres(#[from] PostgresError),
}

impl From<CipherError> for Error {
  fn from(error: CipherError) -> Self {
    Self::Cipher(Box::new(error))
  }
}

/// Search result.
pub type Result<T, E = Error> = StdResult<T, E>;
