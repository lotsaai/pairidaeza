use crate::{Config, Error, RemoteJwksDecoder, RemoteJwksDecoderConfig, Result, api::Api};
use axum::Router;
use jsonwebtoken::{Algorithm, Validation};
use openidconnect::core::CoreProviderMetadata;
use pairidaezad_storage::postgres_pool;
use reqwest::redirect::Policy;
use secrecy::ExposeSecret;
use std::{sync::Arc, time::Duration};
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

/// Configures authentication and composes the real and mock API routers.
///
/// # Errors
/// Returns configuration, discovery, JWKS, or fixture parsing failures before serving requests.
pub async fn application(config: &Config) -> Result<(Router, CancellationToken)> {
  let pool = postgres_pool(config.database_url.expose_secret())?;
  let documents = crate::mock_api::MockDocuments::new()?;
  let workspace = crate::workspace::Workspace::new()?;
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
  let shutdown = decoder.initialize().await?;
  let api = Api {
    decoder: Arc::new(decoder),
    http,
    userinfo,
    pool,
    documents,
    workspace,
  };
  Ok((HttpTelemetry::router(api.router()), shutdown))
}

#[cfg(test)]
mod tests;
