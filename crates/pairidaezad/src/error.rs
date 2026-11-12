use axum::{
  http::StatusCode,
  response::{IntoResponse, Response},
};
use std::io;
use thiserror::Error;

/// Result type for API server operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors raised by API configuration and request handling.
#[derive(Debug, Error)]
pub enum Error {
  /// Bot application operation failed.
  #[error(transparent)]
  Engine(#[from] pairidaezad_engine::Error),
  /// Bot request JSON is malformed.
  #[error("invalid bot request")]
  InvalidBotRequest(#[source] axum::extract::rejection::JsonRejection),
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
  /// PostgreSQL connection configuration failed.
  #[error(transparent)]
  PostgresConfig(#[from] pairidaezad_storage::Error),
  /// PostgreSQL pool checkout failed.
  #[error(transparent)]
  Pool(#[from] deadpool_postgres::PoolError),
  /// Bot definition was invalid.
  #[error(transparent)]
  InvalidBot(#[from] validator::ValidationErrors),
  /// Stored revision cannot be represented by the API.
  #[error("stored bot revision is invalid")]
  InvalidRevision(#[from] std::num::TryFromIntError),
  /// Workspace fixture is missing.
  #[error("workspace fixture is missing")]
  MissingWorkspace,
  /// Workspace document has an invalid required field.
  #[error("invalid workspace field: {0}")]
  InvalidWorkspace(&'static str),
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
      Error::SubjectMismatch => (StatusCode::UNAUTHORIZED, "Authentication failed").into_response(),
      Error::InvalidBotRequest(_) => (StatusCode::BAD_REQUEST, "Invalid bot request").into_response(),
      Error::InvalidBot(_) | Error::Engine(pairidaezad_engine::Error::InvalidRelationship) => {
        (StatusCode::BAD_REQUEST, "Invalid bot").into_response()
      }
      Error::Engine(pairidaezad_engine::Error::NotFound) => StatusCode::NOT_FOUND.into_response(),
      Error::Engine(pairidaezad_engine::Error::Conflict(bot)) => (StatusCode::CONFLICT, axum::Json(*bot)).into_response(),
      Error::Engine(pairidaezad_engine::Error::DefaultBot) => (StatusCode::CONFLICT, "The default bot cannot be deleted").into_response(),
      error @ (Error::Engine(_)
      | Error::Postgres(_)
      | Error::PostgresConfig(_)
      | Error::Pool(_)
      | Error::InvalidRevision(_)
      | Error::MissingWorkspace
      | Error::SerdeJson(_)
      | Error::InvalidWorkspace(_)
      | Error::Time(_)) => {
        tracing::error!(error = ?error, "bot persistence failed");
        (StatusCode::INTERNAL_SERVER_ERROR, "Bot persistence failed").into_response()
      }
      error => {
        tracing::error!(error = %error, "API request failed");
        (StatusCode::BAD_GATEWAY, "Authentication failed").into_response()
      }
    }
  }
}
