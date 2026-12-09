use crate::{Config, Error, RemoteJwksDecoder, RemoteJwksDecoderConfig, Result, api::Api, mock_api::MockDocuments};
use axum::Router;
use jsonwebtoken::{Algorithm, Validation};
use openidconnect::core::CoreProviderMetadata;
use pairidaezad_engine::{Engine, ImportedMessage, Transcripts};
use pairidaezad_storage::postgres_pool;
use reqwest::redirect::Policy;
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

/// The engine over the configured database, content cipher and search index.
async fn engine(config: &Config) -> Result<Engine> {
  let cipher = config.cipher().await?;
  let index = config.search_index(&cipher)?;
  Ok(Engine::new(postgres_pool(config.database_url.expose_secret())?, cipher, index))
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

/// Gives every keyring a new data key version that seals from now on; older versions keep opening until
/// [`reseal_stored_values`] moves the stored values. Answers how many keyrings rotated.
///
/// # Errors
/// Returns a configuration or database failure, or the keyring whose new data key cannot be wrapped or written.
pub async fn rotate_data_keys(config: &Config) -> Result<u64> {
  let engine = engine(config).await?;
  let rotated = async {
    engine.keys.check().await?;
    engine.keys.rotate().await
  }
  .await;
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
  let rewrapped = async {
    engine.keys.check().await?;
    engine.keys.rewrap().await
  }
  .await;
  engine.keys.shutdown().await;
  Ok(rewrapped?)
}

/// Seals again, under its keyring's active data key version, every message and model credential sealed under another. Answers how
/// many values were sealed again.
///
/// # Errors
/// Returns a configuration or database failure, or the value that does not open or seal.
pub async fn reseal_stored_values(config: &Config) -> Result<u64> {
  let engine = engine(config).await?;
  let resealed = async {
    engine.keys.check().await?;
    let messages = engine.transcripts.reseal().await?;
    Ok::<_, Error>(messages.saturating_add(engine.credentials.reseal().await?))
  }
  .await;
  engine.keys.shutdown().await;
  resealed
}

/// The background work [`application`] starts: the JWKS refresh, the re-index of messages indexed under another analyzer version,
/// and the keyrings' change signals.
#[derive(Debug)]
pub struct Background {
  jwks: CancellationToken,
  reindex: CancellationToken,
  reindexing: JoinHandle<()>,
  engine: Engine,
}

impl Background {
  /// Stops the background work and waits for the re-index and the keyrings' to end.
  pub async fn stop(self) {
    self.jwks.cancel();
    self.reindex.cancel();
    if let Err(error) = self.reindexing.await {
      tracing::error!(%error, "the message re-index task failed");
    }
    self.engine.keys.shutdown().await;
  }
}

/// Indexes again, until `stop` is cancelled, every message indexed under another analyzer version, and logs how many.
fn spawn_reindex(transcripts: Transcripts, stop: CancellationToken) -> JoinHandle<()> {
  tokio::spawn(async move {
    tokio::select! {
      () = stop.cancelled() => {}
      outcome = Box::pin(transcripts.reindex()) => match outcome {
        Ok(indexed) => tracing::info!(indexed, "messages indexed"),
        Err(error) => tracing::error!(%error, "re-indexing messages failed"),
      },
    }
  })
}

/// Configures authentication and composes the real and mock API routers, after proving that the configured master key wraps every
/// stored keyring and unwraps its active data key. Stop the returned background work once the server has stopped.
///
/// # Errors
/// Returns configuration, key, discovery, JWKS, or fixture parsing failures before serving requests.
pub async fn application(config: &Config) -> Result<(Router, Background)> {
  let documents = MockDocuments::new()?;
  let engine = engine(config).await?;
  engine.keys.check().await?;
  let added = engine.keys.add_beacon_versions().await?;
  if added > 0 {
    tracing::info!(added, "keyrings given a beacon version for search");
  }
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
  let reindex = CancellationToken::new();
  let background = Background {
    jwks: decoder.initialize().await?,
    reindexing: spawn_reindex(engine.transcripts.clone(), reindex.clone()),
    reindex,
    engine: engine.clone(),
  };
  let api = Api {
    decoder: Arc::new(decoder),
    http,
    userinfo,
    documents,
    engine,
  };
  Ok((HttpTelemetry::router(api.router()), background))
}

#[cfg(test)]
mod tests;
