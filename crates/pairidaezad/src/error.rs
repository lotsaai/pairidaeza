use axum::{
  Json,
  extract::rejection::{JsonRejection, QueryRejection},
  http::{StatusCode, header::InvalidHeaderValue},
  response::{IntoResponse, Response},
};
use email_kit::{message::MailboxParseError, transport::lettre::lettre::transport::smtp::Error as SmtpError};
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
  /// The email transport needs a setting that is not set.
  #[error("the {transport} email transport needs {setting}")]
  MissingEmailSetting {
    /// The selected transport.
    transport: &'static str,
    /// The environment variable that holds the setting.
    setting: &'static str,
  },
  /// PAIRIDAEZA_EMAIL__SMTP_URL is not an SMTP connection URL.
  #[error("PAIRIDAEZA_EMAIL__SMTP_URL is not an SMTP connection URL")]
  SmtpUrl(#[source] SmtpError),
  /// PAIRIDAEZA_EMAIL__FROM is not a mailbox.
  #[error("PAIRIDAEZA_EMAIL__FROM {from:?} is not an email address")]
  EmailSender {
    /// The configured sender.
    from: String,
    /// The parse failure.
    #[source]
    source: MailboxParseError,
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
  /// Stored revision cannot be represented by the API.
  #[error("stored bot revision is invalid")]
  InvalidRevision(#[from] std::num::TryFromIntError),
  /// A fixture document the bootstrap fills is missing.
  #[error("the {0} fixture is missing")]
  MissingFixture(&'static str),
  /// Time arithmetic or parsing failed.
  #[error("time failed")]
  Time(#[from] jiff::Error),
  /// A provider discovery or JWKS request failed.
  #[error(transparent)]
  Http(#[from] reqwest::Error),
  /// JWT decoder initialization failed.
  #[error(transparent)]
  Jwt(#[from] crate::JwtError),
  /// The API audience has not been configured.
  #[error("the Zitadel project ID must not be empty")]
  MissingAudience,
  /// Discovery returned a different issuer.
  #[error("the discovered issuer does not match the configured issuer")]
  IssuerMismatch,
  /// A provider named a voice a response header cannot carry.
  #[error("invalid response header value")]
  Header(#[from] InvalidHeaderValue),
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    match self {
      Error::Engine(EngineError::RejectedToken) => (StatusCode::UNAUTHORIZED, "Authentication failed").into_response(),
      Error::Engine(
        error @ (EngineError::Discovery { .. }
        | EngineError::IssuerMismatch { .. }
        | EngineError::MissingUserInfo { .. }
        | EngineError::UserInfoRequest(_)
        | EngineError::UserInfo(_)
        | EngineError::MissingProfile { .. }),
      ) => {
        tracing::error!(error = %error, "API request failed");
        (StatusCode::BAD_GATEWAY, "Authentication failed").into_response()
      }
      Error::InvalidRequest(_)
      | Error::InvalidQuery(_)
      | Error::Engine(EngineError::EmailRecipient { .. })
      | Error::Engine(EngineError::Invalid(_))
      | Error::Engine(
        EngineError::InvalidRelationship
        | EngineError::InvalidMessageId(_)
        | EngineError::MessageIdClock
        | EngineError::NotAsked
        | EngineError::MissingKey
        | EngineError::NoSignInCode
        | EngineError::UnsupportedProvider { .. }
        | EngineError::InvalidRunId { .. }
        | EngineError::RunIdVersion { .. }
        | EngineError::UnknownTimeZone { .. }
        | EngineError::Archive(_)
        | EngineError::ArchiveIo(_)
        | EngineError::ArchiveRecord(_)
        | EngineError::ArchiveFormat
        | EngineError::InvalidVaultDestination
        | EngineError::VaultUnsupportedAccess
        | EngineError::InvalidMemorySettings
        | EngineError::MemoryIndex,
      ) => (StatusCode::BAD_REQUEST, "Invalid request").into_response(),
      Error::Engine(EngineError::VaultDestinationChanged) => (
        StatusCode::BAD_REQUEST,
        "Remove the existing credential before changing its destination",
      )
        .into_response(),
      Error::Engine(EngineError::VaultVariableTaken { name }) => {
        (StatusCode::BAD_REQUEST, format!("{name} is already exported as the same variable")).into_response()
      }
      Error::Engine(EngineError::VaultFull) => (StatusCode::CONFLICT, "Credential limit reached").into_response(),
      Error::Engine(EngineError::VaultNotInUse) => (StatusCode::CONFLICT, "This Space uses your account's vault").into_response(),
      Error::Engine(EngineError::DeviceLimit { phone }) => (
        StatusCode::CONFLICT,
        if phone {
          "Remove a phone before adding another"
        } else {
          "Remove a computer before adding another"
        },
      )
        .into_response(),
      Error::Engine(
        error @ (EngineError::InvitationLimit
        | EngineError::InvalidDomain { .. }
        | EngineError::OwnerUnchangeable
        | EngineError::SpaceOwner
        | EngineError::SpaceInviteLimit
        | EngineError::ModelNotLockable
        | EngineError::ProviderNotConnected
        | EngineError::ModelNotOnConnection
        | EngineError::ModelWithoutImages
        | EngineError::ThinkingLevel { .. }
        | EngineError::UnknownModel
        | EngineError::RoutineModelHalf
        | EngineError::RoutineThinkingWithoutModel
        | EngineError::ModelRequired
        | EngineError::SharedLoginAgents
        | EngineError::SharedLoginOrigin),
      ) => (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
      Error::Engine(
        error @ (EngineError::InvitationEmail
        | EngineError::DomainNotAllowed { .. }
        | EngineError::BotCreationLocked
        | EngineError::ModelLocked),
      ) => (StatusCode::FORBIDDEN, error.to_string()).into_response(),
      Error::Engine(error @ EngineError::InvitationNotFound) => (StatusCode::NOT_FOUND, error.to_string()).into_response(),
      Error::Engine(error @ (EngineError::AlreadyMember | EngineError::SharedLoginAccessChanged | EngineError::ModelCustomizationOff)) => {
        (StatusCode::CONFLICT, error.to_string()).into_response()
      }
      Error::Engine(EngineError::MemoryConflict) => {
        (StatusCode::CONFLICT, "Document changed. Reopen to edit the latest version.").into_response()
      }
      Error::Engine(error @ EngineError::ModelListing(_)) => {
        tracing::warn!(error = ?error, "a provider did not list its models");
        (StatusCode::BAD_GATEWAY, "The provider did not list its models").into_response()
      }
      Error::Engine(error @ EngineError::SignIn(_)) => {
        tracing::warn!(error = ?error, "a provider did not sign a person in");
        (StatusCode::BAD_GATEWAY, "The provider did not complete the sign-in").into_response()
      }
      Error::Engine(EngineError::SignInState) => (
        StatusCode::CONFLICT,
        "The pasted value belongs to another sign-in. Paste the latest one",
      )
        .into_response(),
      Error::Engine(EngineError::NoKey) => (StatusCode::CONFLICT, "The connection holds no key").into_response(),
      Error::Engine(EngineError::Schedule(schedule)) => {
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
      Error::Engine(
        error @ (EngineError::UnknownVoiceProvider
        | EngineError::NoSpeechModel
        | EngineError::VoiceNotConnected
        | EngineError::VoiceSetup { .. }
        | EngineError::VoiceAccount { .. }
        | EngineError::VoiceRefused { .. }
        | EngineError::VoiceNotConfigured { .. }),
      ) => {
        let message = error.to_string();
        (StatusCode::BAD_REQUEST, message).into_response()
      }
      Error::Engine(error @ EngineError::VoiceUnavailable(_)) => {
        tracing::warn!(error = ?error, "a voice provider is unavailable");
        (
          StatusCode::SERVICE_UNAVAILABLE,
          "The voice service is not responding. Try again in a moment.",
        )
          .into_response()
      }
      Error::Engine(error @ (EngineError::VoiceAnswer { .. } | EngineError::VoiceSay(_))) => {
        tracing::warn!(error = ?error, "a voice provider's answer cannot be used");
        let message = error.to_string();
        (StatusCode::BAD_GATEWAY, message).into_response()
      }
      Error::Engine(error @ (EngineError::EmailMessage(_) | EngineError::EmailSend { .. })) => {
        tracing::error!(error = ?error, "an email was not sent");
        (
          StatusCode::BAD_GATEWAY,
          "The invitation was made, but its email was not sent. Copy its link to share it.",
        )
          .into_response()
      }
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
