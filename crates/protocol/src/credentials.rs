//! HTTP representations of a user's model connections and the models they run for each purpose. A key goes in and never comes back
//! out.

use std::{
  collections::{BTreeMap, HashSet},
  fmt::{Debug, Formatter, Result as FmtResult},
};

use lazy_regex::{Lazy, Regex, lazy_regex};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::{Validate, ValidationError};

use crate::{ThinkingLevel, threads::present};

/// A model API key holds at most this many characters once trimmed.
pub const API_KEY_MAX: usize = 8192;

/// A role holds at most this many backups after its primary.
pub const MODEL_BACKUPS_MAX: usize = 10;

/// A model connection identifier: a UUID in its hyphenated form.
static CREDENTIAL_ID: Lazy<Regex> = lazy_regex!(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$");

/// An absolute `http` or `https` URL.
static HTTP_URL: Lazy<Regex> = lazy_regex!(r"^[hH][tT][tT][pP][sS]?://");

/// The model connection a stored key belongs to, as the request path names it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Validate)]
pub struct CredentialPath {
  /// The connection's identifier, scoped to the caller: a UUID.
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub id: String,
}

/// The wire protocol of an OpenAI-compatible endpoint.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub enum ModelApiProtocol {
  /// Chat completions.
  #[serde(rename = "chat-completions")]
  ChatCompletions,
  /// Responses.
  #[serde(rename = "responses")]
  Responses,
  /// Anthropic messages.
  #[serde(rename = "anthropic-messages")]
  AnthropicMessages,
}

/// How a saved connection authenticates.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub enum ModelAuthKind {
  /// A key.
  #[serde(rename = "api_key")]
  ApiKey,
  /// A sign-in.
  #[serde(rename = "oauth")]
  Oauth,
  /// An OpenAI-compatible endpoint.
  #[serde(rename = "openai_compatible")]
  OpenaiCompatible,
}

/// The settings of one model on a connection.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSettings {
  /// The context window in tokens.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub context_window: Option<u32>,
  /// The most tokens it answers with.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_tokens: Option<u32>,
  /// Whether it reads images.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub images: Option<bool>,
  /// The most images in a prompt.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_images_per_prompt: Option<u32>,
  /// Whether it reasons.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reasoning: Option<bool>,
  /// Its thinking effort.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ThinkingLevel>,
}

/// A connection's settings besides its provider, name, address and key.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase")]
pub struct ModelConnectionSettings {
  /// How it authenticates.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub auth_kind: Option<ModelAuthKind>,
  /// Whether it must be connected again.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reconnect_required: Option<bool>,
  /// The endpoint's name.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 80))]
  pub endpoint_name: Option<String>,
  /// The endpoint's protocol.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub api_protocol: Option<ModelApiProtocol>,
  /// The names of the headers it sends.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 20))]
  pub header_names: Option<Vec<String>>,
  /// The account id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub account_id: Option<String>,
  /// The gateway id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub gateway_id: Option<String>,
  /// The project id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub project_id: Option<String>,
  /// The region.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 80))]
  pub region: Option<String>,
  /// Whether the provider keeps no data.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub zero_data_retention: Option<bool>,
  /// The model it runs by default.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 200))]
  pub model_id: Option<String>,
  /// Its thinking effort.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ThinkingLevel>,
  /// The most tokens it answers with.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_tokens: Option<u32>,
  /// The context window in tokens.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub context_window: Option<u32>,
  /// The models turned on.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 500))]
  pub enabled_model_ids: Option<Vec<String>>,
  /// The models known to read images.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 500))]
  pub vision_model_ids: Option<Vec<String>>,
  /// Settings its models have of their own, by model id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_settings: Option<BTreeMap<String, ModelSettings>>,
  /// What its models run with when they have none of their own, by model id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_defaults: Option<BTreeMap<String, ModelSettings>>,
}

impl ModelConnectionSettings {
  /// Whether the connection runs `model_id`: its default model or one it turned on. A connection that names none runs any.
  #[must_use]
  pub fn runs(&self, model_id: &str) -> bool {
    let named = self
      .model_id
      .as_deref()
      .into_iter()
      .chain(self.enabled_model_ids.iter().flatten().map(String::as_str));
    let mut named = named.peekable();
    named.peek().is_none() || named.any(|id| id == model_id)
  }

  /// The settings `model_id` runs with on this connection: its own, else the connection's defaults for it, else the connection's.
  #[must_use]
  pub fn for_model(&self, model_id: &str) -> ModelSettings {
    let own = self.model_settings.as_ref().and_then(|all| all.get(model_id));
    let defaults = self.model_defaults.as_ref().and_then(|all| all.get(model_id));
    let pick = |field: fn(&ModelSettings) -> Option<u32>| own.and_then(field).or_else(|| defaults.and_then(field));
    ModelSettings {
      context_window: pick(|settings| settings.context_window).or(self.context_window),
      max_tokens: pick(|settings| settings.max_tokens).or(self.max_tokens),
      images: own
        .and_then(|settings| settings.images)
        .or_else(|| defaults.and_then(|settings| settings.images))
        .or_else(|| self.vision_model_ids.as_ref().map(|ids| ids.iter().any(|id| id == model_id))),
      reasoning: own
        .and_then(|settings| settings.reasoning)
        .or_else(|| defaults.and_then(|settings| settings.reasoning)),
      thinking_level: own
        .and_then(|settings| settings.thinking_level)
        .or_else(|| defaults.and_then(|settings| settings.thinking_level))
        .or(self.thinking_level),
      ..ModelSettings::default()
    }
  }
}

/// A connection to store for the caller, replacing any stored under its identifier. A new connection needs its key; saving an
/// existing one without a key keeps the key stored.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "api_key_length", skip_on_field_errors = false))]
pub struct SaveModelCredential {
  /// The connection's provider, 1 to 64 characters.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// What the connection is called, at most 80 characters.
  #[serde(default)]
  #[validate(length(max = 80))]
  pub label: String,
  /// The absolute `http` or `https` URL of the connection's API, for an endpoint the person runs, at most 2048 characters.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 2048), url, regex(path = *HTTP_URL))]
  pub base_url: Option<String>,
  /// The API key, 1 to 8192 characters once trimmed. Never answered back.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub api_key: Option<String>,
  /// The connection's other settings.
  #[serde(default)]
  #[validate(nested)]
  pub settings: ModelConnectionSettings,
}

impl SaveModelCredential {
  /// Trims the API key and the label before validation.
  pub fn normalize(&mut self) {
    if let Some(key) = &mut self.api_key {
      *key = key.trim().to_owned();
    }
    self.label = self.label.trim().to_owned();
  }
}

/// Checks the key's length without the derived validators, which copy the checked value into their error.
fn api_key_length(request: &SaveModelCredential) -> Result<(), ValidationError> {
  match &request.api_key {
    Some(key) if !(1..=API_KEY_MAX).contains(&key.chars().count()) => Err(ValidationError::new("api_key_length")),
    _ => Ok(()),
  }
}

impl Debug for SaveModelCredential {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("SaveModelCredential")
      .field("provider", &self.provider)
      .field("label", &self.label)
      .field("base_url", &self.base_url)
      .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
      .field("settings", &self.settings)
      .finish()
  }
}

/// A saved connection, without its key or sign-in.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelConnectionView {
  /// The connection id.
  pub id: String,
  /// Its provider id.
  pub provider: String,
  /// What it is called.
  pub label: String,
  /// Whether a key is saved: `false` for a connection signed in to its provider.
  pub has_key: bool,
  /// The endpoint's base URL.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub base_url: Option<String>,
  /// Its other settings; `authKind` and `reconnectRequired` say how the server holds it.
  #[serde(flatten)]
  pub settings: ModelConnectionSettings,
}

/// A provider people sign in to with their subscription instead of giving a key.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SignInProvider {
  /// ChatGPT.
  Chatgpt,
  /// Claude Pro or Max.
  Claude,
  /// GitHub Copilot.
  Copilot,
}

impl SignInProvider {
  /// Every provider people sign in to.
  pub const ALL: [Self; 3] = [Self::Chatgpt, Self::Claude, Self::Copilot];

  /// How a sign-in to it goes when the request names no way.
  pub const fn default_mode(self) -> SignInMode {
    match self {
      Self::Chatgpt | Self::Copilot => SignInMode::DeviceCode,
      Self::Claude => SignInMode::RedirectUrl,
    }
  }

  /// Whether people can sign in to it in `mode`.
  pub const fn offers(self, mode: SignInMode) -> bool {
    matches!(
      (self, mode),
      (Self::Chatgpt, _) | (Self::Claude, SignInMode::RedirectUrl) | (Self::Copilot, SignInMode::DeviceCode)
    )
  }
}

impl AsRef<str> for SignInProvider {
  /// The provider id of the connection a sign-in saves: a Claude sign-in saves an `anthropic` connection.
  fn as_ref(&self) -> &str {
    match self {
      Self::Chatgpt => "chatgpt",
      Self::Claude => "anthropic",
      Self::Copilot => "copilot",
    }
  }
}

/// How the person completes a sign-in: by entering a code on the provider's page, or by pasting back the address the provider's
/// page sent their browser to, or the code it shows.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignInMode {
  /// A code the person enters on the provider's page.
  DeviceCode,
  /// The redirect address or code the person pastes back.
  RedirectUrl,
}

/// Starts signing the caller in to a provider; the finished sign-in creates or replaces their connection `credentialId`, keeping its
/// settings.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[validate(schema(function = "offered_mode", skip_on_field_errors = false))]
pub struct StartModelSignIn {
  /// The provider to sign in to.
  pub provider: SignInProvider,
  /// The connection the sign-in saves, scoped to the caller: a UUID.
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub credential_id: String,
  /// What the connection is called, at most 80 characters.
  #[serde(default)]
  #[validate(length(max = 80))]
  pub label: String,
  /// How the person completes it, one the provider offers; the provider's default when absent (a device code for ChatGPT and
  /// Copilot, a pasted redirect address for Claude).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub mode: Option<SignInMode>,
}

impl StartModelSignIn {
  /// How the person completes it.
  pub fn mode(&self) -> SignInMode {
    self.mode.unwrap_or_else(|| self.provider.default_mode())
  }
}

/// Refuses a way of signing in its provider does not offer.
fn offered_mode(start: &StartModelSignIn) -> Result<(), ValidationError> {
  if start.provider.offers(start.mode()) {
    Ok(())
  } else {
    Err(ValidationError::new("sign_in_mode"))
  }
}

/// A sign-in the server started, by how the person completes it, until it expires.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ModelSignIn {
  /// The person enters a code on the provider's page.
  #[serde(rename_all = "camelCase")]
  DeviceCode {
    /// The sign-in's identifier, scoped to the caller: a UUID.
    id: String,
    /// The provider being signed in to.
    provider: SignInProvider,
    /// The HTTPS page where the person enters the code.
    verification_uri: String,
    /// The code the person enters there.
    user_code: String,
    /// How long the sign-in waits for the person, in seconds.
    expires_in_seconds: u64,
  },
  /// The person opens the provider's page, then pastes back the address their browser was sent to, or the code the page shows,
  /// to `POST /me/model-sign-ins/{id}/finish`.
  #[serde(rename_all = "camelCase")]
  RedirectUrl {
    /// The sign-in's identifier, scoped to the caller: a UUID.
    id: String,
    /// The provider being signed in to.
    provider: SignInProvider,
    /// The provider's HTTPS sign-in page.
    authorize_url: String,
    /// How long the sign-in waits for the pasted value, in seconds.
    expires_in_seconds: u64,
  },
}

/// What the person pasted back from the provider's sign-in page: the address their browser was sent to, its query, the
/// `code#state` the page shows, or a bare code. Not checked here: the derived validators would copy the code into their error, and
/// the sign-in refuses a value that holds no code.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FinishModelSignIn {
  /// The pasted value.
  pub pasted: String,
}

impl Debug for FinishModelSignIn {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("FinishModelSignIn").finish_non_exhaustive()
  }
}

/// Where a sign-in is.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ModelSignInState {
  /// Waiting for the person to enter the code or paste the redirect address.
  Pending,
  /// Signed in: the connection is saved.
  Ready,
  /// The sign-in did not finish.
  Error {
    /// What the person reads; the same for every failure.
    error: String,
  },
}

/// The sign-in a request path names.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Validate)]
pub struct SignInPath {
  /// The sign-in's identifier: a UUID.
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub id: String,
}

/// What a person runs a model for.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ModelRole {
  /// Chats.
  Main,
  /// Deciding approvals.
  Approval,
  /// Computer use.
  Computer,
}

impl ModelRole {
  /// Every role.
  pub const ALL: [Self; 3] = [Self::Main, Self::Approval, Self::Computer];
}

impl AsRef<str> for ModelRole {
  /// The role as stored.
  fn as_ref(&self) -> &str {
    match self {
      Self::Main => "main",
      Self::Approval => "approval",
      Self::Computer => "computer",
    }
  }
}

/// The role a request path names.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct RolePath {
  /// The role.
  pub role: ModelRole,
}

/// A model a role runs, on the connection that runs it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChoice {
  /// The provider id.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// The model id.
  #[validate(length(min = 1, max = 200))]
  pub model_id: String,
  /// The connection that runs it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub credential_id: Option<String>,
  /// Its thinking effort.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ThinkingLevel>,
}

/// One role's models: the one that runs first, then the ones that run when it fails, in order.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRoleChoices {
  /// The model that runs first.
  #[validate(nested)]
  pub primary: Option<ModelChoice>,
  /// The models that run when it fails, at most ten.
  #[validate(length(max = 10), nested)]
  pub backups: Vec<ModelChoice>,
}

/// Every role's models.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRoles {
  /// The role that runs chats.
  pub main: ModelRoleChoices,
  /// The role that decides approvals.
  pub approval: ModelRoleChoices,
  /// The role that runs computer use.
  pub computer: ModelRoleChoices,
}

impl ModelRoles {
  /// One role's models.
  #[must_use]
  pub fn get(&self, role: ModelRole) -> &ModelRoleChoices {
    match role {
      ModelRole::Main => &self.main,
      ModelRole::Approval => &self.approval,
      ModelRole::Computer => &self.computer,
    }
  }

  /// One role's models, to change.
  pub fn get_mut(&mut self, role: ModelRole) -> &mut ModelRoleChoices {
    match role {
      ModelRole::Main => &mut self.main,
      ModelRole::Approval => &mut self.approval,
      ModelRole::Computer => &mut self.computer,
    }
  }
}

/// Whether a member's space uses its own models instead of their account's.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceModels {
  /// `true`: the space's own choices run; `false`: the account's do, and the space's own are forgotten.
  pub overridden: bool,
}

/// The models a member runs in one space: whether the space uses its own, and its own choices.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceModelRoles {
  /// `true`: the space's own choices run; `false`: the account's do.
  pub overridden: bool,
  /// The space's own choices; every role is empty while the space follows the account.
  pub roles: ModelRoles,
  /// Whether the model the space's own main role runs reads images where runs use it; absent when it runs none or that cannot be
  /// told.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sees_images: Option<bool>,
}

/// The caller's models: their connections without secrets and the models they run for each purpose across their account.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountModels {
  /// The caller's connections, oldest first.
  pub connections: Vec<ModelConnectionView>,
  /// The models the caller runs for each purpose across their account.
  pub roles: ModelRoles,
  /// What the main role runs while the caller chose no model of their own: the deployment's default model, when an admin set one
  ///.
  pub deployment_primary: Option<ModelChoice>,
  /// Whether the model the main role runs (its primary, else the deployment's default) reads images where runs use it; absent when
  /// it runs none or that cannot be told.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sees_images: Option<bool>,
}

/// A change to one role's models; what it leaves out stays as saved.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRolePatch {
  /// The model that runs first; null removes it, and leaving it out keeps the saved one.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<ModelChoicePatch>, nullable)]
  #[validate(nested)]
  pub primary: Option<Option<ModelChoicePatch>>,
  /// The models that run when it fails, in order: at most ten, each model on each connection once. Leaving it out keeps the saved
  /// ones.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 10), custom(function = distinct_backups), nested)]
  pub backups: Option<Vec<ModelChoicePatch>>,
  /// Refuse saving a space's own models while the space follows the account's.
  #[serde(default)]
  pub require_active_override: bool,
}

/// A model a role runs, as a change names it: a thinking level it leaves out stays as saved for that model.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChoicePatch {
  /// The provider id.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// The model id.
  #[validate(length(min = 1, max = 200))]
  pub model_id: String,
  /// The connection that runs it; without one, the one that ran the model before when only one did.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(regex(path = *CREDENTIAL_ID))]
  pub credential_id: Option<String>,
  /// Its thinking effort; null clears it, and leaving it out keeps the one saved for the model.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<ThinkingLevel>, nullable)]
  pub thinking_level: Option<Option<ThinkingLevel>>,
}

/// Refuses a list that names the same model on the same connection twice.
fn distinct_backups(backups: &[ModelChoicePatch]) -> Result<(), ValidationError> {
  let mut seen = HashSet::with_capacity(backups.len());
  if backups
    .iter()
    .all(|choice| seen.insert((&choice.provider, &choice.model_id, &choice.credential_id)))
  {
    Ok(())
  } else {
    Err(ValidationError::new("distinct").with_message("Backup models must be unique".into()))
  }
}

/// The space whose organization model an account-wide main model choice replaces: the space the caller is in.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct RoleSaveQuery {
  /// The space the caller is in; when it follows the account's models, saving the main model there stops its organization model.
  pub space_id: Option<String>,
}

/// What runs for a person in a space while no bot runs its own model, as their account reads it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSetup {
  /// Neither a main model of theirs nor the deployment's default can run: a bot without its own model runs nothing for them.
  pub needs_model: bool,
  /// The provider of the model that runs: their main model's while it can run, else the deployment's default.
  pub default_provider: Option<String>,
  /// The model that runs.
  pub default_model: Option<String>,
  /// The connection of theirs that runs their main model; none for an organization's or the deployment's.
  pub default_credential_id: Option<String>,
}

/// The connection a disconnect preview is for.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct DisconnectQuery {
  /// The connection.
  pub credential_id: String,
}

/// What disconnecting one connection takes with it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DisconnectPreview {
  /// It runs the main model, in the account's models or a space's own.
  pub main_model: bool,
  /// It serves another choice: a backup, or another purpose's model.
  pub other_choice: bool,
  /// The names of the caller's bots and active routines on the provider, at most three, only for its last connection.
  pub used_by: Vec<String>,
  /// How many of the caller's bots and active routines run on the provider, named or not.
  pub used_by_total: u64,
}

/// A model a role may run, from the server's catalog.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoleModel {
  /// The provider id.
  pub provider: String,
  /// The provider's model identifier.
  pub id: String,
  /// Its name.
  pub label: String,
  /// What the catalog knows of it; absent for a model only a connection names.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub facts: Option<ModelFacts>,
  /// The caller's connections that run it, when they have several of its provider and not all of them do.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub credential_ids: Option<Vec<String>>,
}

/// What the model catalog knows of a model a provider lists.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelFacts {
  /// The context window in tokens, when the catalog names it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub context_window: Option<u32>,
  /// Whether it reads images.
  pub images: bool,
  /// Whether it reasons.
  pub reasoning: bool,
  /// The thinking levels it takes, `off` first when its thinking can be turned off; empty when it does not reason, absent when the
  /// catalog does not say.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub thinking_levels: Option<Vec<ThinkingLevel>>,
}

/// A model a connection's provider lists.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListedModel {
  /// The provider's model identifier.
  pub id: String,
  /// Its name: the provider's, else the catalog's, else its identifier.
  pub name: String,
  /// What the catalog knows of it; absent for a model the catalog does not list.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub facts: Option<ModelFacts>,
}

#[cfg(test)]
mod tests {
  use super::*;

  fn request(api_key: &str) -> SaveModelCredential {
    let mut request = SaveModelCredential {
      provider: "openai".into(),
      label: String::new(),
      base_url: None,
      api_key: Some(api_key.into()),
      settings: ModelConnectionSettings::default(),
    };
    request.normalize();
    request
  }

  #[test]
  fn a_key_holds_one_to_8192_characters_once_trimmed() {
    request("  sk-kept  ").validate().unwrap();
    assert_eq!(request("  sk-kept  ").api_key.as_deref(), Some("sk-kept"));
    assert!(request("   ").validate().is_err());
    request(&"é".repeat(API_KEY_MAX)).validate().unwrap();
    assert!(request(&"é".repeat(API_KEY_MAX + 1)).validate().is_err());
  }

  #[test]
  fn a_rejected_key_is_not_in_the_validation_error() {
    let error = request(&"k".repeat(API_KEY_MAX + 1)).validate().unwrap_err();
    assert!(!format!("{error:?}").contains("kkkk"));
  }

  #[test]
  fn debug_output_hides_the_key() {
    assert!(!format!("{:?}", request("sk-secret")).contains("sk-secret"));
  }

  #[test]
  fn a_base_url_is_an_absolute_http_url() {
    let with = |base_url: &str| SaveModelCredential {
      base_url: Some(base_url.into()),
      ..request("sk")
    };
    with("https://api.example.com/v1").validate().unwrap();
    assert!(with("ftp://api.example.com").validate().is_err());
    assert!(with("api.example.com").validate().is_err());
  }

  #[test]
  fn a_connection_id_is_a_uuid() {
    let path = |id: &str| CredentialPath { id: id.into() };
    path("019b0a00-0000-7000-8000-000000000301").validate().unwrap();
    assert!(path("").validate().is_err());
    assert!(path("anthropic-1").validate().is_err());
    assert!(path("019b0a00-0000-7000-8000-00000000030").validate().is_err());
    assert!(path("a/b").validate().is_err());
  }

  #[test]
  fn a_connection_that_names_models_runs_only_those() {
    let settings = ModelConnectionSettings {
      model_id: Some("gpt-a".into()),
      enabled_model_ids: Some(vec!["gpt-b".into()]),
      ..ModelConnectionSettings::default()
    };
    assert_eq!((settings.runs("gpt-b"), settings.runs("gpt-c")), (true, false));
  }

  #[test]
  fn a_models_own_settings_win_over_the_connections() {
    let settings = ModelConnectionSettings {
      max_tokens: Some(1000),
      model_settings: Some(BTreeMap::from([(
        "gpt-a".to_owned(),
        ModelSettings {
          max_tokens: Some(64),
          ..ModelSettings::default()
        },
      )])),
      ..ModelConnectionSettings::default()
    };
    assert_eq!(
      (settings.for_model("gpt-a").max_tokens, settings.for_model("gpt-b").max_tokens),
      (Some(64), Some(1000))
    );
  }

  #[test]
  fn a_sign_in_takes_only_a_way_its_provider_offers_and_defaults_to_the_providers_own() {
    let start = |provider, mode| StartModelSignIn {
      provider,
      credential_id: "019b0a00-0000-7000-8000-000000000601".into(),
      label: String::new(),
      mode,
    };
    let offered = [
      (SignInProvider::Chatgpt, Some(SignInMode::RedirectUrl)),
      (SignInProvider::Chatgpt, None),
      (SignInProvider::Claude, None),
      (SignInProvider::Copilot, Some(SignInMode::DeviceCode)),
    ];
    let refused = [
      (SignInProvider::Claude, Some(SignInMode::DeviceCode)),
      (SignInProvider::Copilot, Some(SignInMode::RedirectUrl)),
    ];

    assert!(offered.iter().all(|&(provider, mode)| start(provider, mode).validate().is_ok()));
    assert!(refused.iter().all(|&(provider, mode)| start(provider, mode).validate().is_err()));
    assert_eq!(
      SignInProvider::ALL.map(|provider| start(provider, None).mode()),
      [SignInMode::DeviceCode, SignInMode::RedirectUrl, SignInMode::DeviceCode]
    );
  }
}
