use std::{path::PathBuf, str::Utf8Error};

/// Failure to configure a PostgreSQL pool.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
  /// The connection string is malformed.
  #[error("invalid PostgreSQL connection string")]
  Syntax,
  /// The connection string contains invalid UTF-8 in a text field.
  #[error("invalid UTF-8 in PostgreSQL connection string")]
  Utf8(#[from] Utf8Error),
  /// A connection option has an invalid value.
  #[error("invalid PostgreSQL connection option {0}")]
  InvalidOption(&'static str),
  /// A numeric connection option could not be parsed.
  #[error("invalid PostgreSQL connection option {option}")]
  InvalidNumber {
    /// Connection option that held the value.
    option: &'static str,
    /// Integer parsing failure.
    #[source]
    source: std::num::ParseIntError,
  },
  /// A host address could not be parsed.
  #[error("invalid PostgreSQL connection option hostaddr")]
  InvalidHostAddr(#[source] std::net::AddrParseError),
  /// This driver does not implement the option.
  #[error("unsupported PostgreSQL connection option {0:?}")]
  UnsupportedOption(String),
  /// A client certificate and its key must be supplied together.
  #[error("sslcert and sslkey must be specified together")]
  IncompleteIdentity,
  /// TLS settings cannot be used with sslmode=disable.
  #[error("PostgreSQL certificate settings cannot be used with sslmode=disable")]
  TlsDisabled,
  /// Direct TLS requires TLS to be mandatory.
  #[error("sslnegotiation=direct requires sslmode=require or verify-full")]
  DirectTlsMode,
  /// The system CA setting requires explicit hostname verification.
  #[error("sslrootcert=system requires sslmode=verify-full")]
  SystemRootMode,
  /// An explicit certificate or key file could not be loaded.
  #[error("could not load PostgreSQL {option} file {path:?}")]
  Pem {
    /// Connection option that selected the file.
    option: &'static str,
    /// Path supplied in the connection string.
    path: PathBuf,
    /// File or PEM decoding failure.
    #[source]
    source: rustls::pki_types::pem::Error,
  },
  /// The file did not contain any certificates.
  #[error("no PostgreSQL certificates found in {0:?}")]
  EmptyCertificateFile(PathBuf),
  /// The platform trust store contained no usable roots.
  #[error("no usable native PostgreSQL root certificates: {0:?}")]
  NativeRoots(Vec<rustls_native_certs::Error>),
  /// Rustls rejected the configured protocol, certificates, or key.
  #[error("invalid PostgreSQL TLS configuration")]
  Tls(#[from] rustls::Error),
  /// Deadpool could not build the connection pool.
  #[error(transparent)]
  Pool(#[from] deadpool_postgres::BuildError),
  /// A connection outside the pool failed to open or to run a statement.
  #[error(transparent)]
  Postgres(#[from] tokio_postgres::Error),
}

/// Result of configuring a PostgreSQL pool.
pub type Result<T, E = Error> = std::result::Result<T, E>;
