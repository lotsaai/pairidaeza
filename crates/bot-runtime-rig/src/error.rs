use std::result::Result as StdResult;

use bot_runtime::RunFailure;
use rig_agent::completion::PromptError;
use rig_core::{message::EmptyToolName, providers::registry::ConnectError};
use thiserror::Error;

use crate::failure::Diagnosis;

/// A failure to run a bot or call a model through Rig.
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
}

/// Rig adapter result.
pub(crate) type Result<T, E = Error> = StdResult<T, E>;

impl From<&Error> for RunFailure {
  /// What kind of run failure the error is: Rig's own classification for a model call, the run's own reading otherwise.
  fn from(error: &Error) -> Self {
    match error {
      Error::UnsupportedProvider { .. } | Error::MissingBaseUrl | Error::NoModel => Self::ModelRequired,
      Error::Connect(error) => match error.as_ref() {
        ConnectError::MissingKey { .. } => Self::Auth,
        _ => Self::ModelRequired,
      },
      Error::EmptyConversation | Error::ToolName(_) | Error::Unfinished => Self::Internal,
      Error::Run(error) => match error.as_ref() {
        PromptError::Provider(error) => Diagnosis(&error.report()).into(),
        PromptError::Report(report) => Diagnosis(report).into(),
        PromptError::MaxTurns { .. } => Self::Output,
        _ => Self::Internal,
      },
    }
  }
}
