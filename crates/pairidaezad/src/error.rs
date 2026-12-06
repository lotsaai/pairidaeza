use axum::{
  Json,
  extract::rejection::JsonRejection,
  http::StatusCode,
  response::{IntoResponse, Response},
};
use pairidaezad_engine::Error as EngineError;
use std::io;
use thiserror::Error;

/// Result type for API server operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors raised by API configuration and request handling.
#[derive(Debug, Error)]
pub enum Error {
  /// Application operation failed.
  #[error(transparent)]
  Engine(#[from] EngineError),
  /// Request JSON is malformed.
  #[error("invalid request body")]
  InvalidRequest(#[source] JsonRejection),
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
  /// Request content failed validation.
  #[error(transparent)]
  Invalid(#[from] validator::ValidationErrors),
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
  /// The provider no longer accepts the bearer token (revoked, or replaced by a refresh).
  #[error("the provider rejected the access token")]
  RejectedToken,
  /// A required profile field was absent.
  #[error("the provider profile is missing {0}")]
  MissingProfile(&'static str),
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    match self {
      Error::SubjectMismatch | Error::RejectedToken => (StatusCode::UNAUTHORIZED, "Authentication failed").into_response(),
      Error::InvalidRequest(_) | Error::Invalid(_) | Error::Engine(EngineError::InvalidRelationship) => {
        (StatusCode::BAD_REQUEST, "Invalid request").into_response()
      }
      Error::Engine(EngineError::NotFound) => StatusCode::NOT_FOUND.into_response(),
      Error::Engine(EngineError::Forbidden) => StatusCode::FORBIDDEN.into_response(),
      Error::Engine(EngineError::Conflict(bot)) => (StatusCode::CONFLICT, Json(*bot)).into_response(),
      Error::Engine(EngineError::OrganizationConflict(organization)) => (StatusCode::CONFLICT, Json(*organization)).into_response(),
      Error::Engine(EngineError::SpaceConflict(space)) => (StatusCode::CONFLICT, Json(*space)).into_response(),
      Error::Engine(EngineError::DefaultBot) => (StatusCode::CONFLICT, "The default bot cannot be deleted").into_response(),
      Error::Engine(EngineError::DefaultSpace) => (StatusCode::CONFLICT, "The default space cannot be deleted").into_response(),
      Error::Engine(EngineError::PersonalOrganization) => {
        (StatusCode::CONFLICT, "A personal organization cannot be deleted").into_response()
      }
      error @ (Error::Engine(_)
      | Error::Postgres(_)
      | Error::PostgresConfig(_)
      | Error::Pool(_)
      | Error::InvalidRevision(_)
      | Error::MissingWorkspace
      | Error::SerdeJson(_)
      | Error::InvalidWorkspace(_)
      | Error::Time(_)) => {
        tracing::error!(error = ?error, "persistence failed");
        (StatusCode::INTERNAL_SERVER_ERROR, "Persistence failed").into_response()
      }
      error => {
        tracing::error!(error = %error, "API request failed");
        (StatusCode::BAD_GATEWAY, "Authentication failed").into_response()
      }
    }
  }
}
