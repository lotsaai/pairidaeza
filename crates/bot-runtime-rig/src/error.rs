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

#[derive(Debug, Error)]
pub(crate) enum Error {
  #[error("no model adapter serves provider {provider:?}")]
  UnsupportedProvider { provider: String },
  #[error("an OpenAI-compatible connection needs its base URL")]
  MissingBaseUrl,
  #[error("the conversation holds no message to answer")]
  EmptyConversation,
  #[error("connecting to the model failed")]
  Connect(#[source] Box<ConnectError>),
  #[error("a tool has no name")]
  ToolName(#[from] EmptyToolName),
  #[error("the run names no model to call")]
  NoModel,
  #[error("the agent run failed")]
  Run(#[source] Box<PromptError>),
  #[error("the agent run ended without its final response")]
  Unfinished,
  #[error("listing the provider's models failed")]
  Listing(#[source] Box<ProviderError>),
  #[error("reading OpenRouter's media models failed")]
  MediaCatalog(#[source] BoxError),
  #[error("the connection must be signed in again")]
  SignInRequired,
  #[error("no HTTP client reaches the providers")]
  NoHttpClient,
  #[error("registering the signed-in model failed")]
  Register(#[source] Box<ErrorReport>),
  #[error("the sign-in failed")]
  SignIn(#[source] Box<AuthError>),
  #[error("the sign-in gave no device code")]
  NoDeviceCode,
  #[error("the sign-in's store failed")]
  Store(#[source] BoxError),
  #[error("the sign-in kept no credential")]
  NothingKept,
  #[error("the provider offers no device-code sign-in")]
  NoDeviceSignIn,
  #[error("the provider offers no sign-in by a pasted redirect address")]
  NoBrowserSignIn,
  #[error("the sign-in page's address does not parse")]
  AuthorizeUrl(#[source] ParseError),
  #[error("drawing a sign-in's state failed")]
  RandomState(#[source] DecodeError),
  #[error("the provider refused the sign-in: {error}")]
  Refused { error: String },
  #[error("a Claude request's body is not a JSON object")]
  ClaudeBody(#[source] JsonError),
  #[error("a Claude request carries no access token")]
  ClaudeToken,
  #[error("a Claude request's header value is not valid")]
  ClaudeHeader(#[source] InvalidHeaderValue),
  #[error("a Claude request's address does not parse")]
  ClaudeUri(#[source] InvalidUri),
  #[error("renewing the sign-in's credential failed")]
  Renewal(#[source] JoinError),
}

pub(crate) type Result<T, E = Error> = StdResult<T, E>;

impl From<&Error> for RunFailure {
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
