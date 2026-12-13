//! HTTP representations of the models a person makes media with, of the model connections an organization shares with its
//! members, and of the deployment's default model an admin sets.

use std::fmt::{Debug, Formatter, Result as FmtResult};

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

use crate::API_KEY_MAX;

/// A model connection identifier: a UUID in its hyphenated form.
static CONNECTION_ID: Lazy<Regex> = lazy_regex!(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$");

/// An absolute `http` or `https` URL.
static HTTP_URL: Lazy<Regex> = lazy_regex!(r"^[hH][tT][tT][pP][sS]?://");

/// An organization model's key holds at least this many characters once trimmed (rakazo `ORGANIZATION_MODEL_API_KEY_MIN_LENGTH`).
pub const ORGANIZATION_KEY_MIN: usize = 8;

/// A kind of media a model makes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
  /// Images.
  Image,
  /// Videos.
  Video,
}

impl MediaKind {
  /// Every kind.
  pub const ALL: [Self; 2] = [Self::Image, Self::Video];
}

impl AsRef<str> for MediaKind {
  /// The kind as stored.
  fn as_ref(&self) -> &str {
    match self {
      Self::Image => "image",
      Self::Video => "video",
    }
  }
}

/// The kind of media a request path names.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct MediaPath {
  /// The kind.
  pub kind: MediaKind,
}

/// A model one of the person's connections makes media with.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaOption {
  /// The connection's provider.
  pub provider: String,
  /// The model id.
  pub model_id: String,
  /// Its name.
  pub label: String,
  /// The connection that runs it.
  pub credential_id: String,
  /// That connection's name.
  pub connection_label: String,
}

/// The model chosen for one kind of media.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaSelection {
  /// One of the caller's connections: a UUID.
  #[validate(regex(path = *CONNECTION_ID))]
  pub credential_id: String,
  /// The model id, 1 to 200 characters.
  #[validate(length(min = 1, max = 200))]
  pub model_id: String,
}

/// The models of one kind of media.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaView {
  /// What the caller's connections make it with.
  pub options: Vec<MediaOption>,
  /// The one chosen, when one is.
  pub selected: Option<MediaSelection>,
}

/// The models of each kind of media.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaModels {
  /// Images.
  pub image: MediaView,
  /// Videos.
  pub video: MediaView,
}

/// A connection an organization shares, without its key.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationConnection {
  /// The connection id.
  pub id: String,
  /// What it is called.
  pub label: String,
}

/// An organization's shared connections, and the one the caller runs as their main model in its spaces.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrganizationModels {
  /// The shared connections, oldest first.
  pub connections: Vec<OrganizationConnection>,
  /// The one the caller runs as their main model, when they chose one.
  pub selected_id: Option<String>,
  /// Whether the caller adds and removes them: an owner or admin.
  pub can_manage: bool,
}

/// A connection to share with an organization's members: a provider, the one model it runs and its key.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "organization_key_length", skip_on_field_errors = false))]
pub struct AddOrganizationModel {
  /// What it is called, 1 to 80 characters.
  #[validate(length(min = 1, max = 80))]
  pub label: String,
  /// The provider, 1 to 64 characters.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// The model it runs, 1 to 200 characters.
  #[validate(length(min = 1, max = 200))]
  pub model_id: String,
  /// The absolute `http` or `https` URL of an OpenAI-compatible endpoint, at most 2048 characters.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 2048), url, regex(path = *HTTP_URL))]
  pub base_url: Option<String>,
  /// The key, 8 to 8192 characters once trimmed. Never answered back.
  pub api_key: String,
}

impl AddOrganizationModel {
  /// Trims the key and the label before validation.
  pub fn normalize(&mut self) {
    self.api_key = self.api_key.trim().to_owned();
    self.label = self.label.trim().to_owned();
  }
}

/// Checks the key's length without the derived validators, which copy the checked value into their error.
fn organization_key_length(request: &AddOrganizationModel) -> Result<(), ValidationError> {
  if (ORGANIZATION_KEY_MIN..=API_KEY_MAX).contains(&request.api_key.chars().count()) {
    Ok(())
  } else {
    Err(ValidationError::new("api_key_length"))
  }
}

impl Debug for AddOrganizationModel {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AddOrganizationModel")
      .field("label", &self.label)
      .field("provider", &self.provider)
      .field("model_id", &self.model_id)
      .field("base_url", &self.base_url)
      .finish_non_exhaustive()
  }
}

/// The organization connection the caller runs as their main model, or none to run their own again.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectOrganizationModel {
  /// One of the organization's connections: a UUID; null for none.
  #[validate(regex(path = *CONNECTION_ID))]
  pub id: Option<String>,
}

/// A model the deployment's default can run.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelOption {
  /// The model id.
  pub id: String,
  /// Its name.
  pub label: String,
}

/// A provider an admin connects the deployment's default model to with a key, and its models.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelProvider {
  /// The provider id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its models.
  pub models: Vec<DeploymentModelOption>,
}

/// The model members without their own run on, as an admin sees it (rakazo `DeploymentModelSettingsSchema`). The key never comes
/// back: only whether one is saved. A null `provider` means no default is set.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelSettings {
  /// The provider, when a default is set.
  pub provider: Option<String>,
  /// The model, when a default is set.
  pub model_id: Option<String>,
  /// Whether a key is saved.
  pub key_saved: bool,
  /// The providers an admin can connect with a key, and their models.
  pub providers: Vec<DeploymentModelProvider>,
}

/// Sets the deployment's default model, with the key that pays for it, or removes it and its key with a null `provider` (rakazo
/// `DeploymentModelUpdateSchema`).
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "deployment_key_length", skip_on_field_errors = false))]
pub struct DeploymentModelUpdate {
  /// The provider, 1 to 64 characters; null removes the default and its key.
  #[validate(length(min = 1, max = 64))]
  pub provider: Option<String>,
  /// The model, 1 to 256 characters; required with a provider.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 256))]
  pub model_id: Option<String>,
  /// The key, 1 to 8192 characters once trimmed; left out to keep the saved key, which only the same provider can. Never answered
  /// back.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub api_key: Option<String>,
}

impl DeploymentModelUpdate {
  /// Trims the provider, the model and the key before validation.
  pub fn normalize(&mut self) {
    for value in [&mut self.provider, &mut self.model_id, &mut self.api_key].into_iter().flatten() {
      *value = value.trim().to_owned();
    }
  }
}

/// Checks the key's length without the derived validators, which copy the checked value into their error.
fn deployment_key_length(request: &DeploymentModelUpdate) -> Result<(), ValidationError> {
  match &request.api_key {
    Some(key) if !(1..=API_KEY_MAX).contains(&key.chars().count()) => Err(ValidationError::new("api_key_length")),
    _ => Ok(()),
  }
}

impl Debug for DeploymentModelUpdate {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("DeploymentModelUpdate")
      .field("provider", &self.provider)
      .field("model_id", &self.model_id)
      .finish_non_exhaustive()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn add(api_key: &str) -> AddOrganizationModel {
    let mut request = AddOrganizationModel {
      label: " Team ".into(),
      provider: "openai".into(),
      model_id: "gpt-a".into(),
      base_url: None,
      api_key: api_key.into(),
    };
    request.normalize();
    request
  }

  #[test]
  fn an_organization_key_holds_eight_characters_or_more_and_never_shows() {
    add(" sk-12345 ").validate().unwrap();
    assert!(add("sk-1234").validate().is_err());
    assert!(!format!("{:?}", add("sk-secret-key")).contains("sk-secret-key"));
    assert!(!format!("{:?}", add(&"k".repeat(API_KEY_MAX + 1)).validate().unwrap_err()).contains("kkkk"));
  }

  #[test]
  fn a_deployment_key_is_trimmed_and_never_shows() {
    let mut update = DeploymentModelUpdate {
      provider: Some(" openai ".into()),
      model_id: Some(" gpt-a ".into()),
      api_key: Some(" sk-secret-key ".into()),
    };
    update.normalize();
    update.validate().unwrap();
    assert_eq!(update.provider.as_deref(), Some("openai"));
    assert!(!format!("{update:?}").contains("sk-secret-key"));
    update.api_key = Some("  ".into());
    update.normalize();
    assert!(!format!("{:?}", update.validate().unwrap_err()).contains("sk-"));
  }
}
