use crate::{Error, Result};
use confique::{Config as _, env::parse::list_by_comma};
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::{SearchIndex, TextAnalyzer};
use pairidaeza_secrets::{KeyProviderKind, Keys, MasterKeyVersion, Secrets, SymmetricKeyFormat, memory_secrets, vault_secrets};
use pairidaezad_storage::keyring_store;
use secrecy::{ExposeSecret, SecretString};
use secret_vault_value::SecretValue;
use serde::Deserialize;
use std::{net::SocketAddr, num::NonZeroU32, result::Result as StdResult, str::FromStr, sync::Arc};
use thiserror::Error as ThisError;

/// API server and JWT validation settings.
#[derive(confique::Config, Debug, Clone)]
pub struct Config {
  /// The API server's listening address.
  #[config(env = "PAIRIDAEZA_ADDR", default = "127.0.0.1:17810")]
  pub listen: SocketAddr,
  /// PostgreSQL connection string for bot definitions.
  #[config(env = "PAIRIDAEZA_DATABASE_URL")]
  pub database_url: SecretString,
  /// JWT validation settings.
  #[config(nested)]
  pub auth: Auth,
  /// Where the master key that protects stored content comes from.
  #[config(nested)]
  pub secrets: SecretsSettings,
  /// Which key provider wraps the data keys that seal stored content.
  #[config(nested)]
  pub keys: KeySettings,
  /// The email addresses whose owners administer the deployment once their identity provider verified them, comma-separated:
  /// they set the default model members without their own run on.
  #[config(env = "PAIRIDAEZA_ADMIN_EMAILS", parse_env = list_by_comma, default = [])]
  pub admin_emails: Vec<String>,
  /// Whether people see Settings > Computers' setup: where new computers run, and the notice while computers are off on this server
  /// (rakazo `COMPUTER_SETTINGS_ENABLED`).
  #[config(env = "PAIRIDAEZA_COMPUTER_SETTINGS_ENABLED", default = false)]
  pub computer_settings_enabled: bool,
  /// Where the web app is served: invitation links open it there (rakazo `webOrigin`).
  #[config(env = "PAIRIDAEZA_WEB_URL", default = "http://127.0.0.1:17811")]
  pub web_url: String,
}

/// Zitadel issuer, audience, and JWT verification policy.
#[derive(confique::Config, Debug, Clone)]
pub struct Auth {
  /// The expected JWT issuer.
  #[config(env = "PAIRIDAEZA_AUTH__ISSUER", default = "https://auth.lotsa.ai")]
  pub issuer: String,
  /// The API project's expected audience.
  #[config(env = "PAIRIDAEZA_AUTH__PROJECT_ID", default = "")]
  pub project_id: String,
  /// The JWKS cache refresh interval in seconds.
  #[config(env = "PAIRIDAEZA_AUTH__JWKS_REFRESH_SECONDS", default = 600)]
  pub jwks_refresh_seconds: u64,
}

/// Which store the secrets are read from.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SecretsKind {
  /// Secrets given in the environment, for development and tests.
  Env,
  /// A Vault or OpenBao KV v2 store.
  Vault,
}

/// A secrets provider name other than `env` or `vault`.
#[derive(Debug, ThisError)]
#[error("unknown secrets provider {0:?}; expected `env` or `vault`")]
pub struct UnknownSecretsKind(String);

impl FromStr for SecretsKind {
  type Err = UnknownSecretsKind;

  fn from_str(value: &str) -> StdResult<Self, UnknownSecretsKind> {
    match value {
      "env" => Ok(Self::Env),
      "vault" => Ok(Self::Vault),
      other => Err(UnknownSecretsKind(other.to_owned())),
    }
  }
}

/// The secrets provider and its settings.
#[derive(confique::Config, Debug, Clone)]
pub struct SecretsSettings {
  /// `vault` reads secrets from a Vault or OpenBao KV v2 store; `env` serves the secrets in `env_secrets`.
  #[config(env = "PAIRIDAEZA_SECRETS__PROVIDER", parse_env = SecretsKind::from_str)]
  pub provider: SecretsKind,
  /// With `env`: the secrets as comma-separated `name:value` pairs; a master key's value is its 32 bytes in standard base64.
  #[config(env = "PAIRIDAEZA_SECRETS__ENV_SECRETS")]
  pub env_secrets: Option<SecretString>,
  /// With `vault`, and for the `transit` key provider: the store's address, as the Vault and OpenBao tools read it.
  #[config(env = "BAO_ADDR")]
  pub vault_address: Option<String>,
  /// With `vault`, and for the `transit` key provider: the token, as the Vault and OpenBao tools read it.
  #[config(env = "BAO_TOKEN")]
  pub vault_token: Option<SecretString>,
  /// With `vault`: the KV v2 mount that holds the secrets.
  #[config(env = "PAIRIDAEZA_SECRETS__VAULT_MOUNT", default = "secret")]
  pub vault_mount: String,
  /// With `vault`: the path under the mount that holds the secrets, one secret per name. A master key's secret holds its 32 bytes
  /// as an `oct` JSON Web Key: `kty` is `oct` and `k` the bytes in base64url without padding.
  #[config(env = "PAIRIDAEZA_SECRETS__VAULT_PREFIX", default = "pairidaeza")]
  pub vault_prefix: String,
}

/// The key provider that wraps every space's data keys. A space's keyring stays with the provider and master key that wrapped it.
#[derive(confique::Config, Debug, Clone)]
pub struct KeySettings {
  /// `local` wraps in this process under the master keys `master_keys`; `transit` asks OpenBao's Transit engine, which keeps the
  /// master key.
  #[config(env = "PAIRIDAEZA_KEYS__PROVIDER", default = "local")]
  pub provider: String,
  /// With `local`: the master key's name, which every wrapped data key records.
  #[config(env = "PAIRIDAEZA_KEYS__KEK_ID", default = "pairidaeza")]
  pub kek_id: String,
  /// With `local`: the master key versions, comma-separated `version:secret` pairs naming the secret that holds each. The highest
  /// version wraps new data keys; every version unwraps the keys it wrapped, until they are rewrapped.
  #[config(env = "PAIRIDAEZA_KEYS__MASTER_KEYS", parse_env = list_by_comma, default = ["1:master-key"])]
  pub master_keys: Vec<String>,
  /// With `transit`: the mount of the Transit engine.
  #[config(env = "PAIRIDAEZA_KEYS__TRANSIT_MOUNT", default = "transit")]
  pub transit_mount: String,
  /// With `transit`: the Transit key that wraps data keys.
  #[config(env = "PAIRIDAEZA_KEYS__TRANSIT_KEY", default = "pairidaeza-keys")]
  pub transit_key: String,
}

impl SecretsSettings {
  /// The OpenBao address and token, which the `vault` secrets provider and the `transit` key provider share.
  fn vault(&self, needed_by: &'static str) -> Result<(String, SecretValue)> {
    let address = self.vault_address.clone().ok_or(Error::MissingSecretsSetting {
      provider: needed_by,
      setting: "BAO_ADDR",
    })?;
    let token = self.vault_token.as_ref().ok_or(Error::MissingSecretsSetting {
      provider: needed_by,
      setting: "BAO_TOKEN",
    })?;
    Ok((address, SecretValue::from(token.expose_secret())))
  }

  /// The secrets source these settings select, the format a master key's secret holds in it, and the path the source keeps secrets
  /// under.
  ///
  /// # Errors
  /// Returns an error naming the missing setting, a malformed `name:value` pair, or the source's own failure for a malformed
  /// address or token.
  fn source(&self) -> Result<(Secrets, SymmetricKeyFormat, String)> {
    match self.provider {
      SecretsKind::Env => {
        let secrets = self.env_secrets.as_ref().ok_or(Error::MissingSecretsSetting {
          provider: "env",
          setting: "PAIRIDAEZA_SECRETS__ENV_SECRETS",
        })?;
        let pairs = secrets
          .expose_secret()
          .split(',')
          .map(|pair| {
            pair
              .split_once(':')
              .map(|(name, value)| (name.trim().to_owned(), SecretValue::from(value.trim())))
              .ok_or(Error::MalformedEnvSecret)
          })
          .collect::<Result<Vec<_>>>()?;
        Ok((memory_secrets(pairs), SymmetricKeyFormat::Base64, String::new()))
      }
      SecretsKind::Vault => {
        let (address, token) = self.vault("vault")?;
        let prefix = format!("{}/", self.vault_prefix.trim_end_matches('/'));
        Ok((
          vault_secrets(address, token, self.vault_mount.clone())?,
          SymmetricKeyFormat::Jwk,
          prefix,
        ))
      }
    }
  }
}

impl KeySettings {
  /// The configured master key versions, each naming its secret under `prefix`.
  fn master_key_versions(&self, prefix: &str) -> Result<Vec<MasterKeyVersion>> {
    self
      .master_keys
      .iter()
      .map(|pair| {
        let (version, secret) = pair.trim().split_once(':').ok_or_else(|| Error::MalformedMasterKey {
          entry: pair.trim().to_owned(),
        })?;
        let version = version.trim().parse::<NonZeroU32>().map_err(|source| Error::MasterKeyVersion {
          entry: pair.trim().to_owned(),
          source,
        })?;
        Ok(MasterKeyVersion {
          version,
          secret: format!("{prefix}{}", secret.trim()),
        })
      })
      .collect()
  }
}

impl Config {
  /// The key provider these settings select, over the configured secrets source.
  ///
  /// # Errors
  /// Returns an error naming an unknown key provider, a missing or malformed setting, or the provider's own failure, such as a
  /// master key the secrets source does not hold.
  async fn key_provider(&self) -> Result<Keys> {
    match self.keys.provider.trim().parse::<KeyProviderKind>()? {
      KeyProviderKind::Local => {
        let (secrets, format, prefix) = self.secrets.source()?;
        let versions = self.keys.master_key_versions(&prefix)?;
        Ok(Keys::local(secrets.as_ref(), self.keys.kek_id.trim(), &versions, format).await?)
      }
      KeyProviderKind::Transit => {
        let (address, token) = self.secrets.vault("transit")?;
        Ok(Keys::transit(
          address,
          token,
          self.keys.transit_mount.clone(),
          self.keys.transit_key.clone(),
        )?)
      }
    }
  }

  /// The content cipher over the keyrings in the configured database, wrapped by the configured key provider.
  ///
  /// # Errors
  /// Returns the key provider's configuration errors, or an invalid database connection string.
  pub(crate) async fn cipher(&self) -> Result<ContentCipher> {
    let store = keyring_store(self.database_url.expose_secret())?;
    Ok(ContentCipher::new(store, self.key_provider().await?)?)
  }

  /// The search index over `cipher`'s keyrings.
  ///
  /// # Errors
  /// Returns lindera's error when an embedded dictionary does not load.
  pub(crate) fn search_index(&self, cipher: &ContentCipher) -> Result<SearchIndex> {
    let analyzer = TextAnalyzer::new()?;
    Ok(SearchIndex::new(cipher.clone(), Arc::new(analyzer)))
  }
}

impl Config {
  /// Loads API settings from the environment and the user configuration file.
  ///
  /// # Errors
  /// Returns a configuration error for invalid or unreadable settings.
  pub fn load() -> Result<Self> {
    let mut builder = Self::builder().env();
    if let Some(dir) = dirs::config_dir() {
      builder = builder.file(dir.join("pairidaeza").join("backend.toml"));
    }
    Ok(builder.load()?)
  }
}
