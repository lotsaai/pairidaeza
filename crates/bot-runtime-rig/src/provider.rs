//! The provider a model connection names, and how Rig reaches it.

use std::str::FromStr;

use bot_runtime::ModelConnection;
use rig_core::{
  catalog::Catalog,
  driver::DynModel,
  operation::Completion,
  providers::{
    ollama::OllamaConfig,
    openai::wire::{OpenAIConfig, Route},
    registry::{ConnectOptions, ProviderId},
  },
};
use secrecy::ExposeSecret;

use crate::{Error, Result, run::Connect};

/// The provider of an endpoint the person runs at their own address.
const OPENAI_COMPATIBLE: &str = "openai-compatible";

/// A provider the Models page offers, as Rig reaches it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
  /// A vendor of Rig's registry, by its name there.
  Vendor(String),
  /// An Ollama daemon, at the connection's address or the local one.
  Ollama,
  /// An endpoint the person runs, speaking OpenAI's chat protocol.
  Compatible,
}

impl FromStr for Provider {
  type Err = Error;

  /// The provider a connection names, when Rig reaches it with a key.
  fn from_str(provider: &str) -> Result<Self> {
    let vendor = match provider {
      "ollama" => return Ok(Self::Ollama),
      OPENAI_COMPATIBLE => return Ok(Self::Compatible),
      "google" => "gcp.gemini",
      "moonshotai" => "moonshot",
      "xiaomi" => "xiaomimimo",
      other => other,
    };
    ProviderId::catalog(vendor)
      .filter(ProviderId::is_registered)
      .map(|_| Self::Vendor(vendor.to_owned()))
      .ok_or_else(|| Error::UnsupportedProvider {
        provider: provider.to_owned(),
      })
  }
}

impl Provider {
  /// The model `connection` names, reached with its key.
  pub(crate) fn connect(&self, connection: &ModelConnection) -> Result<DynModel<Completion>> {
    let key = connection.api_key.expose_secret().to_owned();
    match self {
      Self::Ollama => {
        let config = match connection.base_url.as_deref() {
          Some(base_url) => OllamaConfig::new().with_base_url(base_url),
          None => OllamaConfig::new(),
        };
        Ok(config.with_api_key(key).client().native_completion(&connection.model).erase())
      }
      Self::Compatible => {
        let base_url = connection.base_url.clone().ok_or(Error::MissingBaseUrl)?;
        Ok(
          OpenAIConfig::new(key)
            .with_base_url(base_url)
            .with_route(Route::Chat)
            .client()
            .completion(&connection.model)
            .erase(),
        )
      }
      Self::Vendor(vendor) => {
        let mut options = ConnectOptions::new().api_key(key);
        if let Some(base_url) = &connection.base_url {
          options = options.base_url(base_url.clone());
        }
        Catalog::builtin()
          .connect_with(format!("{vendor}/{}", connection.model).as_str(), options)
          .map_err(|error| Error::Connect(Box::new(error)))
      }
    }
  }
}

/// Every provider Rig reaches: the connector of the runs the runtime's workers make.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Providers;

impl Providers {
  /// Whether Rig reaches models of `provider`.
  pub(crate) fn serves(provider: &str) -> bool {
    provider.parse::<Provider>().is_ok()
  }
}

impl Connect for Providers {
  fn connect(&mut self, connection: &ModelConnection) -> Result<DynModel<Completion>> {
    connection.provider.parse::<Provider>()?.connect(connection)
  }
}

#[cfg(test)]
mod tests {
  use bot_runtime::RunFailure;
  use secrecy::SecretString;

  use super::*;

  fn connection(provider: &str) -> ModelConnection {
    ModelConnection {
      provider: provider.into(),
      base_url: None,
      model: "deepseek-v4-flash:1017".into(),
      api_key: SecretString::from("key"),
      thinking: None,
      max_tokens: None,
    }
  }

  #[test]
  fn a_provider_rig_does_not_serve_needs_a_model() {
    let failure = "acme".parse::<Provider>().err().map(|error| RunFailure::from(&error));
    assert_eq!(failure, Some(RunFailure::ModelRequired));
  }

  #[test]
  fn an_openai_compatible_connection_without_its_address_needs_a_model() {
    let failure = Provider::Compatible
      .connect(&connection(OPENAI_COMPATIBLE))
      .err()
      .map(|error| RunFailure::from(&error));
    assert_eq!(failure, Some(RunFailure::ModelRequired));
  }
}
