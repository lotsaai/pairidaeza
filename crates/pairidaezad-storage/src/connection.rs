use std::path::{Path, PathBuf};

use deadpool_postgres::{Manager, Pool};
use kms_aead_keyring::store::PostgresKeyringStore;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use rustls::{ClientConfig, RootCertStore};
use tokio_postgres::{
  Config,
  config::{SslMode, SslNegotiation},
};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{Error, Result};

mod parameters;
mod parser;

#[derive(Default)]
struct ConnectionConfig {
  postgres: tokio_postgres::Config,
  verify_full: Option<bool>,
  roots: Option<PathBuf>,
  cert: Option<PathBuf>,
  key: Option<PathBuf>,
}

/// Builds a PostgreSQL pool from a URI or keyword/value connection string.
///
/// In addition to `tokio-postgres` options, accepts `sslrootcert`, `sslcert`,
/// `sslkey`, and `sslmode=verify-full`. It does not open a connection.
///
/// # Errors
/// Returns invalid settings, certificate loading, TLS configuration, or pool build errors.
pub fn postgres_pool(conninfo: &str) -> Result<Pool> {
  let (config, tls) = parse(conninfo)?;
  Ok(Pool::builder(Manager::new(config, tls)).build()?)
}

/// The kms-aead-keyring store on the `kms_keyrings` table, over the TLS the connection string selects.
pub type KeyringRecords = PostgresKeyringStore<MakeRustlsConnect>;

/// The keyring store on the database a URI or keyword/value connection string names, read as [`postgres_pool`] reads it. It does
/// not open a connection: the store opens its own on first use, outside the pool.
///
/// # Errors
/// Returns invalid settings, certificate loading, or TLS configuration errors.
pub fn keyring_store(conninfo: &str) -> Result<KeyringRecords> {
  let (config, tls) = parse(conninfo)?;
  Ok(PostgresKeyringStore::new(config, tls))
}

/// The driver settings and TLS a connection string selects.
pub(crate) fn parse(conninfo: &str) -> Result<(Config, MakeRustlsConnect)> {
  let mut config = parser::parse(conninfo)?;
  let tls = MakeRustlsConnect::new(config.tls()?);
  Ok((config.postgres, tls))
}

impl ConnectionConfig {
  fn param(&mut self, key: &str, value: &str) -> Result<()> {
    match key {
      "sslrootcert" | "sslcert" | "sslkey" if value.is_empty() => {
        let key = match key {
          "sslrootcert" => "sslrootcert",
          "sslcert" => "sslcert",
          _ => "sslkey",
        };
        return Err(Error::InvalidOption(key));
      }
      "sslrootcert" => self.roots = Some(value.into()),
      "sslcert" => self.cert = Some(value.into()),
      "sslkey" => self.key = Some(value.into()),
      "sslmode" if value == "verify-full" => {
        self.verify_full = Some(true);
        self.postgres.ssl_mode(SslMode::Require);
      }
      "sslmode" => {
        self.verify_full = Some(false);
        self.postgres_param(key, value)?;
      }
      _ => self.postgres_param(key, value)?,
    }
    Ok(())
  }

  fn tls(&mut self) -> Result<ClientConfig> {
    let system = self.roots.as_deref() == Some(Path::new("system"));
    if system {
      match self.verify_full {
        None => {
          self.postgres.ssl_mode(SslMode::Require);
        }
        Some(true) => {}
        Some(false) => return Err(Error::SystemRootMode),
      }
    }
    let mode = self.postgres.get_ssl_mode();
    let direct = self.postgres.get_ssl_negotiation() == SslNegotiation::Direct;
    if direct && mode != SslMode::Require {
      return Err(Error::DirectTlsMode);
    }
    if self.cert.is_some() != self.key.is_some() {
      return Err(Error::IncompleteIdentity);
    }
    let mut roots = RootCertStore::empty();
    if mode == SslMode::Disable {
      if self.roots.is_some() || self.cert.is_some() {
        return Err(Error::TlsDisabled);
      }
    } else if let Some(path) = self.roots.as_deref().filter(|_| !system) {
      for cert in Self::certificates("sslrootcert", path)? {
        roots.add(cert)?;
      }
    } else {
      let native = rustls_native_certs::load_native_certs();
      let (_, invalid) = roots.add_parsable_certificates(native.certs);
      if roots.is_empty() {
        return Err(Error::NativeRoots(native.errors));
      }
      if invalid != 0 || !native.errors.is_empty() {
        tracing::warn!(invalid, errors = ?native.errors, "some native PostgreSQL root certificates could not be loaded");
      }
    }
    let builder = ClientConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into())
      .with_safe_default_protocol_versions()?
      .with_root_certificates(roots);
    let mut tls = match (&self.cert, &self.key) {
      (Some(cert), Some(key)) => {
        let chain = Self::certificates("sslcert", cert)?;
        let key = PrivateKeyDer::from_pem_file(key).map_err(|source| Error::Pem {
          option: "sslkey",
          path: key.clone(),
          source,
        })?;
        builder.with_client_auth_cert(chain, key)?
      }
      _ => builder.with_no_client_auth(),
    };
    if direct {
      tls.alpn_protocols.push(b"postgresql".to_vec());
    }
    Ok(tls)
  }

  fn certificates(option: &'static str, path: &Path) -> Result<Vec<CertificateDer<'static>>> {
    let file_error = |source| Error::Pem {
      option,
      path: path.to_owned(),
      source,
    };
    let certificates = CertificateDer::pem_file_iter(path)
      .map_err(file_error)?
      .collect::<std::result::Result<Vec<_>, _>>()
      .map_err(file_error)?;
    if certificates.is_empty() {
      return Err(Error::EmptyCertificateFile(path.to_owned()));
    }
    Ok(certificates)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn url_routes_certificate_settings_to_tls() {
    let config = parser::parse("postgresql://db/app?sslmode=verify-full&sslrootcert=%2Ftls%2Fca%20root.pem&sslcert=%2Ftls%2Fclient.pem&sslkey=%2Ftls%2Fclient.key&sslnegotiation=direct").unwrap();
    assert_eq!(config.postgres.get_dbname(), Some("app"));
    assert_eq!(config.postgres.get_ssl_mode(), SslMode::Require);
    assert_eq!(config.postgres.get_ssl_negotiation(), SslNegotiation::Direct);
    assert_eq!(config.roots.as_deref(), Some(Path::new("/tls/ca root.pem")));
    assert_eq!(config.cert.as_deref(), Some(Path::new("/tls/client.pem")));
    assert_eq!(config.key.as_deref(), Some(Path::new("/tls/client.key")));
  }

  #[test]
  fn missing_explicit_ca_does_not_use_system_roots() {
    assert!(matches!(
      postgres_pool("host=db sslmode=verify-full sslrootcert='Cargo.toml/ca root.pem'"),
      Err(Error::Pem { option: "sslrootcert", .. })
    ));
  }

  #[test]
  fn lone_client_certificate_cannot_be_ignored() {
    assert!(matches!(
      postgres_pool("postgres://db/app?sslcert=client.pem"),
      Err(Error::IncompleteIdentity)
    ));
  }

  #[test]
  fn tls_options_cannot_silently_produce_plaintext() {
    assert!(matches!(
      postgres_pool("host=db sslmode=disable sslrootcert=ca.pem"),
      Err(Error::TlsDisabled)
    ));
    assert!(matches!(
      postgres_pool("host=db sslmode=prefer sslnegotiation=direct"),
      Err(Error::DirectTlsMode)
    ));
  }
}
