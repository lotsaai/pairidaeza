use crate::{Config, Error, RemoteJwksDecoder, RemoteJwksDecoderConfig, Result, api::Api, mock_api::MockDocuments};
use axum::Router;
use jsonwebtoken::{Algorithm, Validation};
use openidconnect::core::CoreProviderMetadata;
use pairidaeza_cipher::ContentCipher;
use pairidaezad_engine::{ImportedMessage, KeyService, TranscriptService};
use pairidaezad_storage::postgres_pool;
use reqwest::redirect::Policy;
use secrecy::ExposeSecret;
use std::{fs, path::Path, sync::Arc, time::Duration};
use telemetry::HttpTelemetry;
use tokio_util::sync::CancellationToken;

fn access_token_validation(issuer: &str, audience: &str) -> Validation {
  let mut validation = Validation::new(Algorithm::RS256);
  validation.algorithms = vec![Algorithm::RS256, Algorithm::RS384, Algorithm::RS512];
  validation.set_issuer(&[issuer]);
  validation.set_audience(&[audience]);
  validation.set_required_spec_claims(&["iss", "sub", "aud", "exp"]);
  validation
}

/// Stores the transcript in the JSON file at `path` (an array of messages), sealed with the configured keys, into the configured
/// database. Importing the same file again changes nothing.
///
/// # Errors
/// Returns a file, JSON, configuration, database or import failure.
pub async fn import_transcript(config: &Config, path: &Path) -> Result<()> {
  let messages: Vec<ImportedMessage> = serde_json::from_slice(&fs::read(path)?)?;
  let cipher = config.cipher().await?;
  let client = postgres_pool(config.database_url.expose_secret())?.get().await?;
  let imported = TranscriptService::new(&client, &cipher).import(&messages).await;
  cipher.shutdown().await;
  Ok(imported?)
}

/// Gives every space a new data key version that seals from now on; older versions keep opening until
/// [`reseal_stored_messages`] moves the messages. Answers how many keyrings rotated.
///
/// # Errors
/// Returns a configuration or database failure, or the keyring whose new data key cannot be wrapped or written.
pub async fn rotate_data_keys(config: &Config) -> Result<u64> {
  let cipher = config.cipher().await?;
  let client = postgres_pool(config.database_url.expose_secret())?.get().await?;
  let rotated = async {
    let keys = KeyService::new(&client, &cipher);
    keys.check().await?;
    keys.rotate().await
  }
  .await;
  cipher.shutdown().await;
  Ok(rotated?)
}

/// Wraps again, under the master key version that wraps new data keys, every space data key that an older version wraps, so that
/// the old version can be removed from the configuration. Answers how many keys were rewrapped.
///
/// # Errors
/// Returns a configuration or database failure, or the key that does not unwrap or wrap.
pub async fn rewrap_data_keys(config: &Config) -> Result<u64> {
  let cipher = config.cipher().await?;
  let client = postgres_pool(config.database_url.expose_secret())?.get().await?;
  let rewrapped = async {
    let keys = KeyService::new(&client, &cipher);
    keys.check().await?;
    keys.rewrap().await
  }
  .await;
  cipher.shutdown().await;
  Ok(rewrapped?)
}

/// Seals again, under its space's active data key version, every message sealed under another. Answers how many messages were
/// sealed again.
///
/// # Errors
/// Returns a configuration or database failure, or the message that does not open or seal.
pub async fn reseal_stored_messages(config: &Config) -> Result<u64> {
  let cipher = config.cipher().await?;
  let client = postgres_pool(config.database_url.expose_secret())?.get().await?;
  let resealed = async {
    KeyService::new(&client, &cipher).check().await?;
    TranscriptService::new(&client, &cipher).reseal().await
  }
  .await;
  cipher.shutdown().await;
  Ok(resealed?)
}

/// The background work [`application`] starts: the JWKS refresh and the keyrings' change signals.
#[derive(Debug)]
pub struct Background {
  jwks: CancellationToken,
  cipher: ContentCipher,
}

impl Background {
  /// Stops the background work and waits for the keyrings' to end.
  pub async fn stop(self) {
    self.jwks.cancel();
    self.cipher.shutdown().await;
  }
}

/// Configures authentication and composes the real and mock API routers, after proving that the configured master key wraps every
/// stored keyring and unwraps its active data key. Stop the returned background work once the server has stopped.
///
/// # Errors
/// Returns configuration, key, discovery, JWKS, or fixture parsing failures before serving requests.
pub async fn application(config: &Config) -> Result<(Router, Background)> {
  let pool = postgres_pool(config.database_url.expose_secret())?;
  let documents = MockDocuments::new()?;
  let cipher = config.cipher().await?;
  KeyService::new(&pool.get().await?, &cipher).check().await?;
  let config = &config.auth;
  if config.project_id.trim().is_empty() {
    return Err(Error::MissingAudience);
  }
  let http = reqwest::Client::builder().redirect(Policy::none()).build()?;
  let metadata: CoreProviderMetadata = http
    .get(format!("{}/.well-known/openid-configuration", config.issuer.trim_end_matches('/')))
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
  if metadata.issuer().as_str() != config.issuer {
    return Err(Error::IssuerMismatch);
  }
  let userinfo = metadata.userinfo_endpoint().ok_or(Error::MissingUserInfo)?.as_str().to_owned();
  let validation = access_token_validation(&config.issuer, &config.project_id);
  let decoder = RemoteJwksDecoder::builder()
    .jwks_url(metadata.jwks_uri().as_str().to_owned())
    .validation(validation)
    .config(
      RemoteJwksDecoderConfig::builder()
        .cache_duration(Duration::from_secs(config.jwks_refresh_seconds))
        .build(),
    )
    .build()?;
  let background = Background {
    jwks: decoder.initialize().await?,
    cipher: cipher.clone(),
  };
  let api = Api {
    decoder: Arc::new(decoder),
    http,
    userinfo,
    pool,
    documents,
    cipher,
  };
  Ok((HttpTelemetry::router(api.router()), background))
}

#[cfg(test)]
mod tests;
