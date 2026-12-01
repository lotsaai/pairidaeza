//! JWT authentication vendored from axum-jwt-auth.
//!
//! Upstream: https://github.com/cmackenzie1/axum-jwt-auth/tree/0855b9cc4dcca4827073b4d7f4efe435a827e8ce
//! License: MIT, retained in `jwtauth/LICENSE`.

mod axum;
mod local;
mod remote;

use std::pin::Pin;
use std::sync::Arc;

use jsonwebtoken::TokenData;
use serde::de::DeserializeOwned;

pub use self::axum::{
  AuthError, BearerTokenExtractor, Claims, CookieTokenExtractor, ExtractorConfig, HeaderTokenExtractor, TokenExtractor,
};
pub use self::local::LocalDecoder;
pub use self::remote::{RemoteJwksDecoder, RemoteJwksDecoderBuilder, RemoteJwksDecoderConfig, RemoteJwksDecoderConfigBuilder};

/// Errors that can occur during JWT decoding and validation.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// The JWT's `kid` (key ID) was not found in the key cache.
  #[error("JWT key not found (kid: {0:?})")]
  KeyNotFound(Option<String>),

  /// Invalid decoder configuration (e.g., missing keys, algorithms, or audience).
  #[error("configuration error: {0}")]
  Configuration(String),

  /// JWT validation or decoding error from the `jsonwebtoken` crate.
  #[error("JWT error: {0}")]
  Jwt(#[from] jsonwebtoken::errors::Error),

  /// HTTP request error when fetching remote JWKS.
  #[error("HTTP request error: {0}")]
  Reqwest(#[from] reqwest::Error),

  /// JWKS refresh failed after exhausting all retry attempts.
  #[error("jwks refresh failed after {retry_count} attempts")]
  JwksRefresh {
    /// Number of refresh attempts made.
    retry_count: usize,
    /// The last attempt's failure, when an attempt ran.
    #[source]
    source: Option<Box<Error>>,
  },
}

/// Trait for decoding and validating JWT tokens.
///
/// Implemented by [`LocalDecoder`] and [`RemoteJwksDecoder`] to provide
/// a unified interface for JWT validation with different key sources.
pub trait JwtDecoder<T>: Send + Sync
where
  T: DeserializeOwned,
{
  /// Decodes and validates a JWT token string, returning the parsed claims.
  ///
  /// # Errors
  ///
  /// Returns an error if the token is invalid, expired, has an invalid signature,
  /// or if the key cannot be found (for remote decoders).
  fn decode<'a>(&'a self, token: &'a str) -> Pin<Box<dyn Future<Output = Result<TokenData<T>, Error>> + Send + 'a>>;
}

/// Type alias for a thread-safe, trait-object decoder suitable for Axum state.
///
/// Use this with `Arc::new(decoder)` to share a decoder across request handlers.
pub type Decoder<T> = Arc<dyn JwtDecoder<T> + Send + Sync>;

#[cfg(test)]
mod tests {
  use std::sync::Arc;
  use std::time::{SystemTime, UNIX_EPOCH};

  use axum::body::Body;
  use axum::http::{Request, StatusCode};
  use axum::response::Response;
  use axum::routing::get;
  use axum::{Json, Router};
  use http_body_util::BodyExt;
  use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, encode};
  use serde_json::{Value, json};
  use tower::ServiceExt;

  use super::{Claims, Decoder, LocalDecoder};

  const SIGNING_KEY: &[u8] = b"test-only-signing-key-not-used-in-production";
  const ISSUER: &str = "https://issuer.test";
  const AUDIENCE: &str = "pairidaeza-api";

  fn claims() -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    json!({"sub": "user-123", "iss": ISSUER, "aud": AUDIENCE, "exp": now + 3600})
  }

  fn token(claims: &Value, key: &[u8]) -> String {
    encode(&Header::new(Algorithm::HS256), claims, &EncodingKey::from_secret(key)).unwrap()
  }

  async fn send(authorization: Option<String>) -> Response {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[AUDIENCE]);
    validation.leeway = 0;
    let decoder: Decoder<Value> = Arc::new(LocalDecoder::new(vec![DecodingKey::from_secret(SIGNING_KEY)], validation).unwrap());
    let app = Router::new()
      .route("/private", get(|user: Claims<Value>| async move { Json(user.claims) }))
      .with_state(decoder);
    let mut request = Request::builder().uri("/private");
    if let Some(authorization) = authorization {
      request = request.header("authorization", authorization);
    }
    app.oneshot(request.body(Body::empty()).unwrap()).await.unwrap()
  }

  async fn request(token: Option<String>) -> Response {
    send(token.map(|token| format!("Bearer {token}"))).await
  }

  #[tokio::test]
  async fn verified_token_returns_authenticated_subject() {
    let response = request(Some(token(&claims(), SIGNING_KEY))).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let claims: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(claims["sub"], "user-123");
  }

  #[tokio::test]
  async fn missing_bearer_token_is_unauthorized() {
    assert_eq!(request(None).await.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn malformed_authorization_header_is_unauthorized() {
    let response = send(Some("Basic dXNlcjpwYXNz".to_owned())).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn forged_signature_is_unauthorized() {
    let forged = token(&claims(), b"different-test-only-signing-key");
    assert_eq!(request(Some(forged)).await.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn wrong_issuer_is_unauthorized() {
    let mut claims = claims();
    claims["iss"] = json!("https://other-issuer.test");
    assert_eq!(request(Some(token(&claims, SIGNING_KEY))).await.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn wrong_audience_is_unauthorized() {
    let mut claims = claims();
    claims["aud"] = json!("other-api");
    assert_eq!(request(Some(token(&claims, SIGNING_KEY))).await.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn expired_token_is_unauthorized() {
    let mut claims = claims();
    claims["exp"] = json!(1);
    assert_eq!(request(Some(token(&claims, SIGNING_KEY))).await.status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn unapproved_algorithm_is_unauthorized() {
    let token = encode(&Header::new(Algorithm::HS384), &claims(), &EncodingKey::from_secret(SIGNING_KEY)).unwrap();
    assert_eq!(request(Some(token)).await.status(), StatusCode::UNAUTHORIZED);
  }
}
