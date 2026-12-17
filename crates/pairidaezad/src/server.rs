use crate::{
  Config, Error, RemoteJwksDecoder, RemoteJwksDecoderConfig, Result,
  api::{Api, Engine},
  mock_api::MockDocuments,
};
use axum::Router;
use bot_runtime_rig::RigRuntime;
use jsonwebtoken::{Algorithm, Validation};
use openidconnect::core::CoreProviderMetadata;
use pairidaezad_engine::{Admins, ImportedMessage, RememberedDocument, Settings, UserInfo};
use pairidaezad_storage::{listener, postgres_pool};
use reqwest::{Client, redirect::Policy};
use secrecy::ExposeSecret;
use std::{fs, path::Path, sync::Arc, time::Duration};
use telemetry::HttpTelemetry;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

fn access_token_validation(issuer: &str, audience: &str) -> Validation {
  let mut validation = Validation::new(Algorithm::RS256);
  validation.algorithms = vec![Algorithm::RS256, Algorithm::RS384, Algorithm::RS512];
  validation.set_issuer(&[issuer]);
  validation.set_audience(&[audience]);
  validation.set_required_spec_claims(&["iss", "sub", "aud", "exp"]);
  validation
}

/// The engine over the configured database, keys, search index, email transport, identity provider and bot runtime, without
/// contacting any of them: the engine discovers the identity provider when an operation first needs it.
async fn engine(config: &Config) -> Result<Engine> {
  let http = Client::builder().redirect(Policy::none()).build()?;
  let cipher = config.cipher().await?;
  let index = config.search_index(&cipher)?;
  let url = config.database_url.expose_secret();
  let settings = Settings {
    admins: Admins::new(&config.admin_emails),
    web_url: config.web_url.clone(),
    computer_settings_enabled: config.computer_settings_enabled,
    userinfo: UserInfo::new(http, config.auth.issuer.clone()),
  };
  Ok(Engine::new(
    postgres_pool(url)?,
    cipher,
    index,
    listener(url)?,
    config.email.mail()?,
    settings,
    RigRuntime::new,
  ))
}

/// Stores the transcript in the JSON file at `path` (an array of messages), sealed with the configured keys, into the configured
/// database. Importing the same file again changes nothing.
///
/// # Errors
/// Returns a file, JSON, configuration, database or import failure.
pub async fn import_transcript(config: &Config, path: &Path) -> Result<()> {
  let messages: Vec<ImportedMessage> = serde_json::from_slice(&fs::read(path)?)?;
  let engine = engine(config).await?;
  let imported = engine.transcripts.import(&messages).await;
  engine.keys.shutdown().await;
  Ok(imported?)
}

/// Writes the shared memory documents in the JSON file at `path` (an array of `bot`, `path` and `content`), each as its bot's memory
/// tool writes it, sealed with the configured keys, into the configured database: all of them, or none.
///
/// # Errors
/// Returns a file, JSON, configuration, database or cipher failure, or a bot that does not exist.
pub async fn import_memory(config: &Config, path: &Path) -> Result<()> {
  let documents: Vec<RememberedDocument> = serde_json::from_slice(&fs::read(path)?)?;
  let engine = engine(config).await?;
  let imported = engine.import_memory(&documents).await;
  engine.keys.shutdown().await;
  Ok(imported?)
}

/// Gives every keyring a new data key version that seals from now on; older versions keep opening until
/// [`reseal_stored_values`] moves the stored values. Answers how many keyrings rotated.
///
/// # Errors
/// Returns a configuration or database failure, or the keyring whose new data key cannot be wrapped or written.
pub async fn rotate_data_keys(config: &Config) -> Result<u64> {
  let engine = engine(config).await?;
  let rotated = engine.rotate_keys().await;
  engine.keys.shutdown().await;
  Ok(rotated?)
}

/// Wraps again, under the master key version that wraps new data keys, every data key that an older version wraps, so that
/// the old version can be removed from the configuration. Answers how many keys were rewrapped.
///
/// # Errors
/// Returns a configuration or database failure, or the key that does not unwrap or wrap.
pub async fn rewrap_data_keys(config: &Config) -> Result<u64> {
  let engine = engine(config).await?;
  let rewrapped = engine.rewrap_keys().await;
  engine.keys.shutdown().await;
  Ok(rewrapped?)
}

/// Seals again, under its keyring's active data key version, every message, model credential, task prompt, vault value, memory
/// document, memory provider secret and voice connection secret sealed under another.
/// Answers how many values were sealed again.
///
/// # Errors
/// Returns a configuration or database failure, or the value that does not open or seal.
pub async fn reseal_stored_values(config: &Config) -> Result<u64> {
  let engine = engine(config).await?;
  let resealed = engine.reseal().await;
  engine.keys.shutdown().await;
  Ok(resealed?)
}

/// The background work [`application`] starts: the JWKS refresh and the engine's own, which ends the event streams the server serves
/// when it stops.
#[derive(Debug)]
pub struct Background {
  jwks: CancellationToken,
  working: JoinHandle<()>,
  engine: Engine,
}

impl Background {
  /// A token that, once cancelled, ends the event streams the server serves and stops the engine's background work, so a graceful
  /// shutdown need not wait for followers to leave.
  pub fn stopping(&self) -> CancellationToken {
    self.engine.stopping()
  }

  /// Stops the background work and waits for the engine's and the keyrings' to end.
  pub async fn stop(self) {
    self.jwks.cancel();
    self.engine.stopping().cancel();
    if let Err(error) = self.working.await {
      tracing::error!(%error, "the engine's background work failed");
    }
    self.engine.keys.shutdown().await;
  }
}

/// Configures authentication and composes the real and mock API routers, then starts the engine, which first proves that the
/// configured master key wraps every stored keyring and unwraps its active data key. Stop the returned background work once the
/// server has stopped.
///
/// # Errors
/// Returns configuration, discovery, JWKS, key, or fixture parsing failures before serving requests.
pub async fn application(config: &Config) -> Result<(Router, Background)> {
  let documents = MockDocuments::new()?;
  if config.auth.project_id.trim().is_empty() {
    return Err(Error::MissingAudience);
  }
  let auth = &config.auth;
  let metadata: CoreProviderMetadata = Client::builder()
    .redirect(Policy::none())
    .build()?
    .get(format!("{}/.well-known/openid-configuration", auth.issuer.trim_end_matches('/')))
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
  if metadata.issuer().as_str() != auth.issuer {
    return Err(Error::IssuerMismatch);
  }
  let engine = engine(config).await?;
  let decoder = RemoteJwksDecoder::builder()
    .jwks_url(metadata.jwks_uri().as_str().to_owned())
    .validation(access_token_validation(&auth.issuer, &auth.project_id))
    .config(
      RemoteJwksDecoderConfig::builder()
        .cache_duration(Duration::from_secs(auth.jwks_refresh_seconds))
        .build(),
    )
    .build()?;
  let jwks = decoder.initialize().await?;
  let background = Background {
    working: engine.start().await?,
    jwks,
    engine: engine.clone(),
  };
  let api = Api {
    decoder: Arc::new(decoder),
    documents,
    engine,
  };
  Ok((HttpTelemetry::router(api.router()), background))
}

#[cfg(test)]
mod tests;
