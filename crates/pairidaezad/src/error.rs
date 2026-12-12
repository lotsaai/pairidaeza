use axum::{
  Json,
  extract::rejection::{JsonRejection, QueryRejection},
  http::StatusCode,
  response::{IntoResponse, Response},
};
use pairidaeza_cipher::Error as CipherError;
use pairidaeza_search::Error as SearchError;
use pairidaeza_secrets::Error as SecretsError;
use pairidaezad_engine::Error as EngineError;
use std::{io, num::ParseIntError};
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
  /// Request query is malformed.
  #[error("invalid request query")]
  InvalidQuery(#[source] QueryRejection),
  /// The secrets or key provider needs a setting that is not set.
  #[error("the {provider} provider needs {setting}")]
  MissingSecretsSetting {
    /// The selected provider.
    provider: &'static str,
    /// The environment variable that holds the setting.
    setting: &'static str,
  },
  /// An `env` secret is not a `name:value` pair.
  #[error("PAIRIDAEZA_SECRETS__ENV_SECRETS holds an entry that is not a name:value pair")]
  MalformedEnvSecret,
  /// A master key entry is not a `version:secret` pair.
  #[error("PAIRIDAEZA_KEYS__MASTER_KEYS entry {entry:?} is not a version:secret pair")]
  MalformedMasterKey {
    /// The entry.
    entry: String,
  },
  /// A master key entry's version is not a positive integer.
  #[error("PAIRIDAEZA_KEYS__MASTER_KEYS entry {entry:?} has no positive version")]
  MasterKeyVersion {
    /// The entry.
    entry: String,
    /// The parse failure.
    #[source]
    source: ParseIntError,
  },
  /// The secrets or key provider could not be built.
  #[error(transparent)]
  Secrets(#[from] SecretsError),
  /// The content cipher could not be built, or the stored keys do not open with the configured master key.
  #[error(transparent)]
  Cipher(#[from] CipherError),
  /// The search analyzer's dictionaries could not be loaded.
  #[error(transparent)]
  Search(#[from] SearchError),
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
  /// Request content failed validation.
  #[error(transparent)]
  Invalid(#[from] validator::ValidationErrors),
  /// Stored revision cannot be represented by the API.
  #[error("stored bot revision is invalid")]
  InvalidRevision(#[from] std::num::TryFromIntError),
  /// A fixture document the bootstrap fills is missing.
  #[error("the {0} fixture is missing")]
  MissingFixture(&'static str),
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
      Error::InvalidRequest(_)
      | Error::InvalidQuery(_)
      | Error::Invalid(_)
      | Error::Engine(
        EngineError::InvalidRelationship
        | EngineError::InvalidMessageId(_)
        | EngineError::MessageIdClock
        | EngineError::NotAsked
        | EngineError::MissingKey
        | EngineError::InvalidRunId { .. }
        | EngineError::RunIdVersion { .. },
      ) => (StatusCode::BAD_REQUEST, "Invalid request").into_response(),
      Error::Engine(EngineError::Schedule(schedule)) => {
        // The runtime's own words name the pattern or zone the caller sent, and nothing of the server.
        let message = schedule.to_string();
        (StatusCode::BAD_REQUEST, message).into_response()
      }
      Error::Engine(EngineError::RoutineConflict(routine)) => (StatusCode::CONFLICT, Json(*routine)).into_response(),
      Error::Engine(EngineError::RoutineLimit { max }) => (
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("A bot may have at most {max} active routines"),
      )
        .into_response(),
      Error::Engine(EngineError::CreatorNotMember) => (
        StatusCode::UNPROCESSABLE_ENTITY,
        "The routine's creator is no longer a member of its space",
      )
        .into_response(),
      Error::Engine(EngineError::ModelRequired) => (StatusCode::UNPROCESSABLE_ENTITY, "Connect a model to chat").into_response(),
      Error::Engine(EngineError::NotFound | EngineError::UnknownId(_)) => StatusCode::NOT_FOUND.into_response(),
      Error::Engine(EngineError::Forbidden | EngineError::NotYours) => StatusCode::FORBIDDEN.into_response(),
      Error::Engine(EngineError::Conflict(bot)) => (StatusCode::CONFLICT, Json(*bot)).into_response(),
      Error::Engine(EngineError::OrganizationConflict(organization)) => (StatusCode::CONFLICT, Json(*organization)).into_response(),
      Error::Engine(EngineError::SpaceConflict(space)) => (StatusCode::CONFLICT, Json(*space)).into_response(),
      Error::Engine(EngineError::DefaultBot) => (StatusCode::CONFLICT, "The default bot cannot be deleted").into_response(),
      Error::Engine(EngineError::DefaultSpace) => (StatusCode::CONFLICT, "The default space cannot be deleted").into_response(),
      Error::Engine(EngineError::PersonalOrganization) => {
        (StatusCode::CONFLICT, "A personal organization cannot be deleted").into_response()
      }
      Error::Engine(EngineError::BotThread) => (StatusCode::CONFLICT, "A bot's own chat is deleted with the bot").into_response(),
      Error::Engine(EngineError::MessageIdTaken) => (StatusCode::CONFLICT, "The message identifier is taken").into_response(),
      Error::Engine(EngineError::AlreadyAnswered) => (StatusCode::CONFLICT, "The question is already answered").into_response(),
      Error::Engine(EngineError::NotRetryable) => (StatusCode::CONFLICT, "The reply cannot be retried").into_response(),
      error @ (Error::Engine(_)
      | Error::Postgres(_)
      | Error::PostgresConfig(_)
      | Error::InvalidRevision(_)
      | Error::MissingFixture(_)
      | Error::SerdeJson(_)
      | Error::Search(_)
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
