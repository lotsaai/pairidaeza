use axum::{
  http::StatusCode,
  response::{IntoResponse, Response},
};
use std::io;
use thiserror::Error;

/// Result alias for the crate-root [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Errors produced by the API server.
#[derive(Debug, Error)]
pub enum Error {
  /// Config failed to load from the environment.
  #[error(transparent)]
  ConfigLoad(#[from] confique::Error),
  /// The server socket failed.
  #[error(transparent)]
  Io(#[from] io::Error),
  /// A configured or discovered URL does not parse.
  #[error("url parse failed")]
  UrlParse(#[from] url::ParseError),
  /// JSON serialization or deserialization failed.
  #[error("json failed")]
  SerdeJson(#[from] serde_json::Error),
  /// PostgreSQL request failed.
  #[error(transparent)]
  Postgres(#[from] tokio_postgres::Error),
  /// PostgreSQL pool checkout failed.
  #[error(transparent)]
  Pool(#[from] deadpool_postgres::PoolError),
  /// PostgreSQL pool configuration failed.
  #[error(transparent)]
  PoolBuild(#[from] deadpool_postgres::BuildError),
  /// Bot definition was invalid.
  #[error(transparent)]
  InvalidBot(#[from] bot_runtime::Error),
  /// Stored revision cannot be represented by the API.
  #[error("stored bot revision is invalid")]
  InvalidRevision(#[from] std::num::TryFromIntError),
  /// Workspace fixture is missing.
  #[error("workspace fixture is missing")]
  MissingWorkspace,
  /// Time arithmetic or parsing failed.
  #[error("time failed")]
  Time(#[from] jiff::Error),
  /// A provider discovery, JWKS, or profile request failed.
  #[error(transparent)]
  Http(#[from] reqwest::Error),
  /// The provider returned an invalid or mismatched UserInfo response.
  #[error(transparent)]
  UserInfo(#[from] openidconnect::UserInfoError<reqwest::Error>),
  /// JWT decoder initialization failed.
  #[error(transparent)]
  Jwt(#[from] crate::JwtError),
  /// The API audience has not been configured.
  #[error("the Zitadel project ID must not be empty")]
  MissingAudience,
  /// Discovery returned a different issuer.
  #[error("the discovered issuer does not match the configured issuer")]
  IssuerMismatch,
  /// Discovery omitted the profile endpoint.
  #[error("the provider has no UserInfo endpoint")]
  MissingUserInfo,
  /// The profile does not belong to the bearer-token subject.
  #[error("the UserInfo subject does not match the access token")]
  SubjectMismatch,
  /// A required profile field was absent.
  #[error("the provider profile is missing {0}")]
  MissingProfile(&'static str),
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    match self {
      Error::SubjectMismatch => (StatusCode::UNAUTHORIZED, "the provider profile does not match the access token").into_response(),
      error @ (Error::Postgres(_)
      | Error::Pool(_)
      | Error::PoolBuild(_)
      | Error::InvalidRevision(_)
      | Error::InvalidBot(_)
      | Error::MissingWorkspace
      | Error::SerdeJson(_)
      | Error::Time(_)) => {
        tracing::error!(error = ?error, "bot persistence failed");
        (StatusCode::INTERNAL_SERVER_ERROR, "Bot persistence failed").into_response()
      }
      error => {
        tracing::error!(error = %error, "API request failed");
        (StatusCode::BAD_GATEWAY, "the identity provider request failed").into_response()
      }
    }
  }
}
