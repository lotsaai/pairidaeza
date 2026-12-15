use std::result::Result as StdResult;

use base64::DecodeError;
use bot_runtime::RunFailure;
use http::{header::InvalidHeaderValue, uri::InvalidUri};
use rig_agent::completion::PromptError;
use rig_core::{
  ProviderError,
  error::{BoxError, ErrorReport},
  message::EmptyToolName,
  providers::{auth::AuthError, registry::ConnectError},
};
use serde_json::Error as JsonError;
use thiserror::Error;
use tokio::task::JoinError;
use url::ParseError;

use crate::failure::Diagnosis;

/// A failure to run a bot, call a model or sign a person in through Rig.
#[derive(Debug, Error)]
pub(crate) enum Error {
  /// No adapter serves the provider.
  #[error("no model adapter serves provider {provider:?}")]
  UnsupportedProvider {
    /// The provider named.
    provider: String,
  },
  /// An OpenAI-compatible connection names no address.
  #[error("an OpenAI-compatible connection needs its base URL")]
  MissingBaseUrl,
  /// The conversation holds nothing to answer.
  #[error("the conversation holds no message to answer")]
  EmptyConversation,
  /// Rig could not connect to the provider's model.
  #[error("connecting to the model failed")]
  Connect(#[source] Box<ConnectError>),
  /// A tool has no name.
  #[error("a tool has no name")]
  ToolName(#[from] EmptyToolName),
  /// The run names no model to call.
  #[error("the run names no model to call")]
  NoModel,
  /// Rig's agent run failed.
  #[error("the agent run failed")]
  Run(#[source] Box<PromptError>),
  /// Rig's agent run ended without its final response.
  #[error("the agent run ended without its final response")]
  Unfinished,
  /// The provider did not list its models.
  #[error("listing the provider's models failed")]
  Listing(#[source] Box<ProviderError>),
  /// OpenRouter's catalog of its image or video models did not answer, or did not read.
  #[error("reading OpenRouter's media models failed")]
  MediaCatalog(#[source] BoxError),
  /// The connection's sign-in ended: the person must sign in again.
  #[error("the connection must be signed in again")]
  SignInRequired,
  /// The build has no HTTP client to reach providers with.
  #[error("no HTTP client reaches the providers")]
  NoHttpClient,
  /// The signed-in model could not be registered in the run's handler table.
  #[error("registering the signed-in model failed")]
  Register(#[source] Box<ErrorReport>),
  /// Rig's sign-in failed: the provider refused, the code expired, or the provider did not answer.
  #[error("the sign-in failed")]
  SignIn(#[source] Box<AuthError>),
  /// The sign-in ended before the provider gave a device code.
  #[error("the sign-in gave no device code")]
  NoDeviceCode,
  /// The store of a sign-in failed: Rig's token store, or the host that keeps the sign-in.
  #[error("the sign-in's store failed")]
  Store(#[source] BoxError),
  /// The sign-in finished but kept no credential.
  #[error("the sign-in kept no credential")]
  NothingKept,
  /// The provider offers no sign-in by a device code.
  #[error("the provider offers no device-code sign-in")]
  NoDeviceSignIn,
  /// The provider offers no sign-in by a pasted redirect address.
  #[error("the provider offers no sign-in by a pasted redirect address")]
  NoBrowserSignIn,
  /// A sign-in page's address does not parse.
  #[error("the sign-in page's address does not parse")]
  AuthorizeUrl(#[source] ParseError),
  /// A sign-in's random state could not be drawn.
  #[error("drawing a sign-in's state failed")]
  RandomState(#[source] DecodeError),
  /// The provider's sign-in page refused the sign-in, with the OAuth error it names.
  #[error("the provider refused the sign-in: {error}")]
  Refused {
    /// The `error` the page sent back, such as `access_denied`.
    error: String,
  },
  /// A Claude request's body is not a JSON object.
  #[error("a Claude request's body is not a JSON object")]
  ClaudeBody(#[source] JsonError),
  /// A Claude request carries no access token to send as a bearer token.
  #[error("a Claude request carries no access token")]
  ClaudeToken,
  /// A Claude request's header value is not one HTTP takes.
  #[error("a Claude request's header value is not valid")]
  ClaudeHeader(#[source] InvalidHeaderValue),
  /// A Claude request's address does not take the beta query.
  #[error("a Claude request's address does not parse")]
  ClaudeUri(#[source] InvalidUri),
  /// The task that renews a signed-in connection's credential ended without an answer.
  #[error("renewing the sign-in's credential failed")]
  Renewal(#[source] JoinError),
}

/// Rig adapter result.
pub(crate) type Result<T, E = Error> = StdResult<T, E>;

impl From<&Error> for RunFailure {
  /// What kind of run failure the error is: Rig's own classification for a model call, the run's own reading otherwise.
  fn from(error: &Error) -> Self {
    match error {
      Error::UnsupportedProvider { .. } | Error::MissingBaseUrl | Error::NoModel => Self::ModelRequired,
      Error::SignInRequired => Self::SignIn,
      Error::Connect(error) => match error.as_ref() {
        ConnectError::MissingKey { .. } => Self::Auth,
        _ => Self::ModelRequired,
      },
      Error::EmptyConversation
      | Error::ToolName(_)
      | Error::Unfinished
      | Error::Listing(_)
      | Error::MediaCatalog(_)
      | Error::NoHttpClient
      | Error::Register(_)
      | Error::SignIn(_)
      | Error::NoDeviceCode
      | Error::Store(_)
      | Error::NothingKept
      | Error::NoDeviceSignIn
      | Error::NoBrowserSignIn
      | Error::AuthorizeUrl(_)
      | Error::RandomState(_)
      | Error::Refused { .. }
      | Error::ClaudeBody(_)
      | Error::ClaudeToken
      | Error::ClaudeHeader(_)
      | Error::ClaudeUri(_)
      | Error::Renewal(_) => Self::Internal,
      Error::Run(error) => match error.as_ref() {
        PromptError::Provider(error) => Diagnosis(&error.report()).into(),
        PromptError::Report(report) => Diagnosis(report).into(),
        PromptError::MaxTurns { .. } => Self::Output,
        _ => Self::Internal,
      },
    }
  }
}
