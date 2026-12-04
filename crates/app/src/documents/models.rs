//! The `models` document: the account Models page's catalog, connections, roles and sign-in answers.

use nsh_core::{
  element::{JsHost, JsIn, JsOwned, PropError, TsTypes},
  prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::{
  record::StringRecord,
  union::{declare, first},
};

/// How much effort a model spends thinking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelThinkingLevel {
  /// No extra thinking.
  Off,
  /// The least.
  Minimal,
  /// Low.
  Low,
  /// Medium.
  Medium,
  /// High.
  High,
  /// Extra high.
  Xhigh,
  /// The most.
  Max,
}

/// The wire protocol of an OpenAI-compatible endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelApiProtocol {
  /// Chat completions.
  #[prop(rename = "chat-completions")]
  #[serde(rename = "chat-completions")]
  ChatCompletions,
  /// Responses.
  #[prop(rename = "responses")]
  #[serde(rename = "responses")]
  Responses,
  /// Anthropic messages.
  #[prop(rename = "anthropic-messages")]
  #[serde(rename = "anthropic-messages")]
  AnthropicMessages,
}

/// A routing setting a provider needs besides the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelRoutingField {
  /// The account id.
  AccountId,
  /// The gateway id.
  GatewayId,
  /// The project id.
  ProjectId,
  /// The region.
  Region,
}

/// How a provider can be connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelAuth {
  /// With a key.
  #[prop(rename = "api-key")]
  #[serde(rename = "api-key")]
  ApiKey,
  /// By signing in.
  #[prop(rename = "oauth")]
  #[serde(rename = "oauth")]
  Oauth,
  /// Either.
  #[prop(rename = "both")]
  #[serde(rename = "both")]
  Both,
}

/// How a provider's subscription sign-in works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelSignInKind {
  /// A code the user types at the provider.
  #[prop(rename = "device-code")]
  #[serde(rename = "device-code")]
  DeviceCode,
  /// A page that shows a code to paste back.
  #[prop(rename = "auth-url")]
  #[serde(rename = "auth-url")]
  AuthUrl,
}

/// How a saved connection authenticates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelAuthKind {
  /// A key.
  #[prop(rename = "api_key")]
  #[serde(rename = "api_key")]
  ApiKey,
  /// A sign-in.
  #[prop(rename = "oauth")]
  #[serde(rename = "oauth")]
  Oauth,
  /// An OpenAI-compatible endpoint.
  #[prop(rename = "openai_compatible")]
  #[serde(rename = "openai_compatible")]
  OpenaiCompatible,
}

/// A setting the provider makes the user turn on before its sign-in can work.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSignInSetup {
  /// What to turn on.
  pub label: String,
  /// Where to turn it on.
  pub url: String,
  /// A remark about it.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
}

/// A provider group of the catalog and its first model.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelProvider {
  /// The provider id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its first model's id.
  pub model: String,
  /// That model's label.
  pub label: String,
  /// What the plan people sign in with is called.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub subscription_name: Option<String>,
  /// How it can be connected.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub auth: Option<ModelAuth>,
  /// The sign-in button's label.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub oauth_label: Option<String>,
  /// How its sign-in works.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub sign_in: Option<ModelSignInKind>,
  /// A setting its sign-in needs.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub sign_in_setup: Option<ModelSignInSetup>,
  /// The routing settings it needs.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub routing_fields: Option<Vec<ModelRoutingField>>,
  /// Whether it has a data retention control.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub data_retention_control: Option<bool>,
}

/// A further model of a provider.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelCatalogModel {
  /// The provider id.
  pub provider: String,
  /// The model id.
  pub id: String,
  /// Its label.
  pub label: String,
  /// Whether it reads images.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub images: Option<bool>,
  /// Whether its settings can be changed.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub live: Option<bool>,
  /// The efforts it offers.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub thinking_levels: Option<Vec<ModelThinkingLevel>>,
}

/// A hosted OpenAI-compatible endpoint.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelPreset {
  /// The preset id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its base URL.
  pub base_url: String,
  /// Whether it lists its models without a key.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub public_models: Option<bool>,
  /// The protocol it speaks.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub api_protocol: Option<ModelApiProtocol>,
}

/// The settings of one model on a connection.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSettings {
  /// The context window in tokens.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub context_window: Option<u32>,
  /// The most tokens it answers with.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub max_tokens: Option<u32>,
  /// Whether it reads images.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub images: Option<bool>,
  /// The most images in a prompt.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub max_images_per_prompt: Option<u32>,
  /// Whether it reasons.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub reasoning: Option<bool>,
  /// Its thinking effort.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ModelThinkingLevel>,
}

/// A saved connection to a provider.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelConnection {
  /// The connection id.
  pub id: String,
  /// Its provider id.
  pub provider: String,
  /// What it is called.
  pub label: String,
  /// Whether a key or sign-in is saved.
  pub has_key: bool,
  /// How it authenticates.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub auth_kind: Option<ModelAuthKind>,
  /// Whether it must be connected again.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub reconnect_required: Option<bool>,
  /// The endpoint's base URL.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub base_url: Option<String>,
  /// The endpoint's name.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub endpoint_name: Option<String>,
  /// The endpoint's protocol.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub api_protocol: Option<ModelApiProtocol>,
  /// The names of the headers it sends.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub header_names: Option<Vec<String>>,
  /// The account id.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub account_id: Option<String>,
  /// The gateway id.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub gateway_id: Option<String>,
  /// The project id.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub project_id: Option<String>,
  /// The region.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub region: Option<String>,
  /// Whether the provider keeps no data.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub zero_data_retention: Option<bool>,
  /// The model it runs by default.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub model_id: Option<String>,
  /// Its thinking effort.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ModelThinkingLevel>,
  /// The most tokens it answers with.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub max_tokens: Option<u32>,
  /// The context window in tokens.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub context_window: Option<u32>,
  /// The models turned on.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub enabled_model_ids: Option<Vec<String>>,
  /// The models known to read images.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub vision_model_ids: Option<Vec<String>>,
  /// Settings its models have of their own, by model id.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub model_settings: Option<StringRecord<ModelSettings>>,
  /// What its models run with when they have none of their own, by model id.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub model_defaults: Option<StringRecord<ModelSettings>>,
}

/// A model a role runs.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChoice {
  /// The provider id.
  pub provider: String,
  /// The model id.
  pub model_id: String,
  /// The connection that runs it.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub credential_id: Option<String>,
  /// Its thinking effort.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub thinking_level: Option<ModelThinkingLevel>,
}

/// One role's models.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRoleView {
  /// The model that runs first.
  pub primary: Option<ModelChoice>,
  /// The models that run when it fails.
  pub backups: Vec<ModelChoice>,
  /// The deployment's model for the role.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub deployment_primary: Option<ModelChoice>,
  /// Whether the deployment's model is included.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub deployment_included: Option<bool>,
  /// Whether the model is known to read images.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub sees_images: Option<bool>,
}

/// The models of every role.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRoles {
  /// The role that runs chats.
  pub main: ModelRoleView,
  /// The role that decides approvals.
  pub approval: ModelRoleView,
  /// The role that runs computer use.
  pub computer: ModelRoleView,
}

/// What the account's own settings say about the user.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMe {
  /// Whether no model is connected yet.
  pub needs_model: bool,
  /// Whether the user administers the deployment.
  pub is_admin: bool,
  /// The provider of the host's credential.
  pub host_credential_provider: String,
  /// Where the host's credential comes from.
  pub host_credential_source: String,
}

/// A model that makes media.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMediaOption {
  /// The provider id.
  pub provider: String,
  /// The model id.
  pub model_id: String,
  /// Its label.
  pub label: String,
  /// The connection that runs it.
  pub credential_id: String,
  /// That connection's name.
  pub connection_label: String,
}

/// The media model in use.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMediaSelection {
  /// The connection that runs it.
  pub credential_id: String,
  /// The model id.
  pub model_id: String,
}

/// The models of one kind of media.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMediaView {
  /// The models to pick from.
  pub options: Vec<ModelMediaOption>,
  /// The one in use.
  pub selected: Option<ModelMediaSelection>,
}

/// The models of each kind of media.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMedia {
  /// Image models.
  pub image: ModelMediaView,
  /// Video models.
  pub video: ModelMediaView,
}

/// A connection the organization shares.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelOrganizationConnection {
  /// The connection id.
  pub id: String,
  /// What it is called.
  pub label: String,
}

/// The organization's shared connections.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelOrganization {
  /// The shared connections.
  pub connections: Vec<ModelOrganizationConnection>,
  /// The one in use.
  pub selected_id: Option<String>,
  /// Whether the user manages them.
  pub can_manage: bool,
}

/// A model the deployment offers.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDeploymentModel {
  /// The model id.
  pub id: String,
  /// Its label.
  pub label: String,
}

/// A provider the deployment offers.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDeploymentProvider {
  /// The provider id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its models.
  pub models: Vec<ModelDeploymentModel>,
}

/// The deployment's own model.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDeployment {
  /// The provider chosen.
  pub provider: Option<String>,
  /// The model chosen.
  pub model_id: Option<String>,
  /// Whether its key is saved.
  pub key_saved: bool,
  /// The providers to pick from.
  pub providers: Vec<ModelDeploymentProvider>,
}

/// A bot that runs its own model.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelBotRef {
  /// The bot id.
  pub id: String,
  /// Its name.
  pub name: String,
}

/// The only mode of a device-code sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelDeviceCodeMode {
  /// A code the user types at the provider.
  #[prop(rename = "device-code")]
  #[serde(rename = "device-code")]
  DeviceCode,
}

/// The only mode of an auth-url sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum ModelAuthUrlMode {
  /// A page that shows a code to paste back.
  #[prop(rename = "auth-url")]
  #[serde(rename = "auth-url")]
  AuthUrl,
}

/// A sign-in the server started with a device code the user types at the provider.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDeviceCodeBegin {
  /// Always `device-code`.
  pub mode: ModelDeviceCodeMode,
  /// The sign-in's id.
  pub login_id: String,
  /// The provider id.
  pub provider: String,
  /// Where to type the code.
  pub verification_uri: String,
  /// The code.
  pub user_code: String,
  /// Seconds until the code expires.
  pub expires_in_seconds: u64,
}

/// A sign-in the server started with a page that shows a code to paste back.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAuthUrlBegin {
  /// Always `auth-url`.
  pub mode: ModelAuthUrlMode,
  /// The sign-in's id.
  pub login_id: String,
  /// The provider id.
  pub provider: String,
  /// The page to open.
  pub verification_uri: String,
  /// Seconds until the sign-in expires.
  pub expires_in_seconds: u64,
}

/// A sign-in the server started: a device code the user types at the provider, or a page that shows a code to paste back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ModelOAuthBegin {
  /// A device code.
  DeviceCode(ModelDeviceCodeBegin),
  /// A page.
  AuthUrl(ModelAuthUrlBegin),
}

impl JsValue for ModelOAuthBegin {
  fn ts_type(types: &mut TsTypes) -> String {
    let variants = [ModelDeviceCodeBegin::ts_type(types), ModelAuthUrlBegin::ts_type(types)];
    declare(
      types,
      "ModelOAuthBegin",
      "A sign-in the server started: a device code the user types at the provider, or a page that shows a code to paste back.",
      &variants,
    )
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    first(
      value,
      "ModelOAuthBegin",
      &[
        |v| ModelDeviceCodeBegin::from_js(v).map(Self::DeviceCode),
        |v| ModelAuthUrlBegin::from_js(v).map(Self::AuthUrl),
      ],
    )
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    match self {
      Self::DeviceCode(begin) => begin.to_js(host),
      Self::AuthUrl(begin) => begin.to_js(host),
    }
  }
}

/// The state of the account Models page.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelsState {
  /// The provider groups of the catalog.
  pub providers: Vec<ModelProvider>,
  /// The further models of the providers.
  pub models: Vec<ModelCatalogModel>,
  /// The hosted OpenAI-compatible endpoints.
  pub presets: Vec<ModelPreset>,
  /// The saved connections.
  pub connections: Vec<ModelConnection>,
  /// The models of each role.
  pub roles: ModelRoles,
  /// What the account says about the user.
  pub me: ModelMe,
  /// What the server answers a sign-in with, by provider.
  pub sign_in_answers: StringRecord<ModelOAuthBegin>,
  /// The media models.
  pub media: ModelMedia,
  /// The organization's shared connections.
  pub organization: ModelOrganization,
  /// The deployment's own model.
  pub deployment: ModelDeployment,
  /// The bots that run their own model.
  pub bots_with_own_model: Vec<ModelBotRef>,
  /// The models an endpoint listed.
  pub probe_models: Vec<String>,
  /// What the server answers a model probe with.
  pub probe_answer: Vec<String>,
}

/// The `models` document: its revision and state.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelsDocument {
  /// The revision of the document.
  pub revision: u64,
  /// Its state.
  pub state: ModelsState,
}

/// Decodes the `models` document the server sends.
#[module]
pub struct ModelsDecoder;

#[module]
impl ModelsDecoder {
  /// The document in `text`.
  pub fn decode(text: String) -> Result<ModelsDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use serde_json::{Value, json};

  use super::*;

  #[test]
  fn fixture_round_trips() {
    let state: Value = serde_json::from_str(include_str!("../../../pairidaezad/fixtures/models.json")).unwrap();
    let text = json!({ "revision": 1, "state": state }).to_string();
    let document = ModelsDecoder::decode(text).unwrap();
    assert_eq!(serde_json::to_value(&document.state).unwrap(), state);
  }
}
