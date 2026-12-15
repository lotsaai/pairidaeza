//! HTTP representations of the providers the server calls models of, the hosted OpenAI-compatible endpoints it knows, and the probe
//! of an OpenAI-compatible endpoint's models.

use std::fmt::{Debug, Formatter, Result as FmtResult};

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

use crate::{API_KEY_MAX, ModelApiProtocol, SignInProvider};

/// A model connection identifier: a UUID in its hyphenated form.
static CREDENTIAL_ID: Lazy<Regex> = lazy_regex!(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$");

/// An absolute `http` or `https` URL.
static HTTP_URL: Lazy<Regex> = lazy_regex!(r"^[hH][tT][tT][pP][sS]?://");

/// How a provider can be connected.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub enum ProviderAuth {
  /// With a key.
  #[serde(rename = "api-key")]
  ApiKey,
  /// By signing in.
  #[serde(rename = "oauth")]
  Oauth,
  /// Either.
  #[serde(rename = "both")]
  Both,
}

/// A routing setting a provider needs besides the key.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum RoutingField {
  /// The account id.
  AccountId,
  /// The gateway id.
  GatewayId,
  /// The project id.
  ProjectId,
  /// The region.
  Region,
}

/// A setting the provider makes the person turn on before its sign-in can work.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignInSetup {
  /// What to turn on.
  pub label: String,
  /// Where to turn it on.
  pub url: String,
  /// A remark about it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
}

/// A provider the server calls models of, with the model it recommends.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogProvider {
  /// The identifier a connection names it with.
  pub id: String,
  /// Its name.
  pub name: String,
  /// The model it recommends; empty for an endpoint the person names.
  pub model: String,
  /// That model's name.
  pub label: String,
  /// What the plan people sign in with is called.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub subscription_name: Option<String>,
  /// How it can be connected; a key when absent.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub auth: Option<ProviderAuth>,
  /// The sign-in button's label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub oauth_label: Option<String>,
  /// The provider `POST /me/model-sign-ins` signs in to, when people may sign in.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sign_in: Option<SignInProvider>,
  /// A setting its sign-in needs.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sign_in_setup: Option<SignInSetup>,
  /// The routing settings it needs.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub routing_fields: Option<Vec<RoutingField>>,
  /// Whether it has a data retention control.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub data_retention_control: Option<bool>,
}

/// A hosted OpenAI-compatible endpoint.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompatiblePreset {
  /// The preset id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its base URL.
  pub base_url: String,
  /// Whether it lists its models without a key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub public_models: Option<bool>,
  /// The protocol it speaks.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub api_protocol: Option<ModelApiProtocol>,
}

/// The providers the server calls models of, and the hosted OpenAI-compatible endpoints it knows.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelCatalog {
  /// The providers, in the order the page offers them.
  pub providers: Vec<CatalogProvider>,
  /// The hosted endpoints.
  pub presets: Vec<CompatiblePreset>,
}

/// A provider's models to list before a connection to it is saved: an OpenAI-compatible endpoint's, or with `provider` another
/// provider's, with the key given, else the key of the caller's connection named.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "probe_checks", skip_on_field_errors = false))]
pub struct ProbeModels {
  /// The provider whose models to list, as the catalog names it; an OpenAI-compatible endpoint when absent. At most 64 characters.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 64))]
  pub provider: Option<String>,
  /// The absolute `http` or `https` URL of the endpoint, at most 2048 characters; required for an OpenAI-compatible endpoint.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 2048), url, regex(path = *HTTP_URL))]
  pub base_url: Option<String>,
  /// The key to list with, at most 8192 characters. Never answered back.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub api_key: Option<String>,
  /// The caller's connection whose key lists, when no key is given: a UUID.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub credential_id: Option<String>,
}

/// Checks the key's length without the derived validators, which copy the checked value into their error, and that a probe without a
/// provider names the OpenAI-compatible endpoint's address it is listed at.
fn probe_checks(request: &ProbeModels) -> Result<(), ValidationError> {
  if let Some(key) = &request.api_key
    && key.chars().count() > API_KEY_MAX
  {
    return Err(ValidationError::new("api_key_length"));
  }
  if request.provider.is_none() && request.base_url.is_none() {
    return Err(ValidationError::new("base_url_required"));
  }
  Ok(())
}

impl Debug for ProbeModels {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("ProbeModels")
      .field("provider", &self.provider)
      .field("base_url", &self.base_url)
      .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
      .field("credential_id", &self.credential_id)
      .finish()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_probe_names_an_http_endpoint_and_hides_its_key() {
    let probe = |base_url: &str| ProbeModels {
      provider: None,
      base_url: Some(base_url.into()),
      api_key: Some("sk-secret".into()),
      credential_id: None,
    };
    probe("https://api.example.com/v1").validate().unwrap();
    assert!(probe("ftp://api.example.com").validate().is_err());
    assert!(!format!("{:?}", probe("https://api.example.com/v1")).contains("sk-secret"));
    let unnamed = ProbeModels {
      base_url: None,
      ..probe("https://api.example.com/v1")
    };
    assert!(unnamed.validate().is_err());
    let vendor = ProbeModels {
      provider: Some("openrouter".into()),
      ..unnamed
    };
    vendor.validate().unwrap();
  }
}
