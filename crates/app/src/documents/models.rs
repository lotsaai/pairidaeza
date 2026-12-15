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

/// The provider a subscription sign-in signs in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelSignInProvider {
  /// ChatGPT.
  Chatgpt,
  /// Claude Pro or Max.
  Claude,
  /// GitHub Copilot.
  Copilot,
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
  /// The provider its sign-in signs in to, when people may sign in.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub sign_in: Option<ModelSignInProvider>,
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

/// The providers the server calls models of, and the hosted OpenAI-compatible endpoints it knows.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelCatalog {
  /// The provider groups.
  pub providers: Vec<ModelProvider>,
  /// The hosted endpoints.
  pub presets: Vec<ModelPreset>,
}

/// The caller's connections and the models each role runs across their account.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountModels {
  /// The saved connections, oldest first.
  pub connections: Vec<ModelConnection>,
  /// The models of each role.
  pub roles: ModelRoles,
  /// What the main role runs while the caller chose no model: the deployment's default, when an admin set one.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub deployment_primary: Option<ModelChoice>,
  /// Whether the model the main role runs reads images; absent when it runs none or that cannot be told.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sees_images: Option<bool>,
}

/// A model the deployment's default can run.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelOption {
  /// The model id.
  pub id: String,
  /// Its name.
  pub label: String,
}

/// A provider an admin connects the deployment's default to with a key.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelProvider {
  /// The provider id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// Its models.
  pub models: Vec<DeploymentModelOption>,
}

/// The deployment's default model as an admin sees it; the key never comes back.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeploymentModelSettings {
  /// The provider, when a default is set.
  pub provider: Option<String>,
  /// The model, when a default is set.
  pub model_id: Option<String>,
  /// Whether a key is saved.
  pub key_saved: bool,
  /// The providers an admin can choose.
  pub providers: Vec<DeploymentModelProvider>,
}

/// A model a role may run, from the server's catalog and the caller's connections.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRoleModel {
  /// The provider id.
  pub provider: String,
  /// The model id.
  pub id: String,
  /// Its name.
  pub label: String,
  /// Whether it reads images; absent for a model only a connection names.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub images: Option<bool>,
  /// The efforts it takes, `off` first when its thinking can be turned off; absent when the catalog does not say.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub thinking_levels: Option<Vec<ModelThinkingLevel>>,
  /// The caller's connections that run it, when they have several of its provider and not all of them do.
  #[prop(skip_none)]
  #[serde(skip_serializing_if = "Option::is_none")]
  pub credential_ids: Option<Vec<String>>,
}

/// What disconnecting one connection takes with it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDisconnectPreview {
  /// It runs the main model, in the account's models or a space's own.
  pub main_model: bool,
  /// It serves another choice: a backup, or another purpose's model.
  pub other_choice: bool,
  /// The names of the caller's bots and active routines on the provider, at most three, only for its last connection.
  pub used_by: Vec<String>,
  /// How many of the caller's bots and active routines run on the provider, named or not.
  pub used_by_total: u32,
}

/// What runs for the caller in a space while no bot runs its own model, and whether they need to connect one.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSetup {
  /// Neither a main model of theirs nor the deployment's default can run.
  pub needs_model: bool,
  /// The provider of the model that runs.
  pub default_provider: Option<String>,
  /// The model that runs.
  pub default_model: Option<String>,
  /// The connection of theirs that runs their main model; none for an organization's or the deployment's.
  pub default_credential_id: Option<String>,
}

/// What the catalog knows of a model a provider lists.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedFacts {
  images: bool,
  #[serde(default)]
  thinking_levels: Option<Vec<ModelThinkingLevel>>,
}

/// A model a role may run, as the server answers it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RoleModelAnswer {
  provider: String,
  id: String,
  label: String,
  #[serde(default)]
  facts: Option<ListedFacts>,
  #[serde(default)]
  credential_ids: Option<Vec<String>>,
}

/// A model a connection's provider or an endpoint lists.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Listed {
  id: String,
  name: String,
  #[serde(default)]
  facts: Option<ListedFacts>,
}

/// A sign-in as the server answers its start.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum Started {
  #[serde(rename_all = "camelCase")]
  DeviceCode {
    id: String,
    provider: String,
    verification_uri: String,
    user_code: String,
    expires_in_seconds: u64,
  },
  #[serde(rename_all = "camelCase")]
  RedirectUrl {
    id: String,
    provider: String,
    authorize_url: String,
    expires_in_seconds: u64,
  },
}

/// Where a sign-in is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelSignInStatus {
  /// Waiting for the person.
  Pending,
  /// Signed in: the connection is saved.
  Ready,
  /// It did not finish.
  Error,
}

/// Where a sign-in is, with what went wrong when it did not finish.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSignInState {
  /// Where it is.
  pub status: ModelSignInStatus,
  /// What the person reads when it did not finish.
  #[prop(skip_none)]
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error: Option<String>,
}

/// Decodes the answers of the Models page's routes.
#[module]
pub struct ModelsDecoder;

fn decoded<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, String> {
  serde_json::from_str(text).map_err(|e| e.to_string())
}

#[module]
impl ModelsDecoder {
  /// `GET /models/catalog`.
  pub fn catalog(text: String) -> Result<ModelCatalog, String> {
    decoded(&text)
  }

  /// `GET /me/models`.
  pub fn account(text: String) -> Result<AccountModels, String> {
    decoded(&text)
  }

  /// `GET` and `PUT /admin/deployment-model`.
  pub fn deployment(text: String) -> Result<DeploymentModelSettings, String> {
    decoded(&text)
  }

  /// `GET /me/models/{id}/models`: the models the connection's `provider` lists, as catalog models whose settings can be changed.
  pub fn listed(text: String, provider: String) -> Result<Vec<ModelCatalogModel>, String> {
    let listed: Vec<Listed> = decoded(&text)?;
    Ok(
      listed
        .into_iter()
        .map(|model| ModelCatalogModel {
          provider: provider.clone(),
          id: model.id,
          label: model.name,
          images: model.facts.as_ref().map(|facts| facts.images),
          live: Some(true),
          thinking_levels: model.facts.and_then(|facts| facts.thinking_levels),
        })
        .collect(),
    )
  }

  /// `POST /models/probe`: the ids of the models the endpoint lists.
  pub fn probe(text: String) -> Result<Vec<String>, String> {
    let listed: Vec<Listed> = decoded(&text)?;
    Ok(listed.into_iter().map(|model| model.id).collect())
  }

  /// `POST /me/model-sign-ins`: the started sign-in as the sign-in steps show it.
  pub fn sign_in(text: String) -> Result<ModelOAuthBegin, String> {
    Ok(match decoded::<Started>(&text)? {
      Started::DeviceCode {
        id,
        provider,
        verification_uri,
        user_code,
        expires_in_seconds,
      } => ModelOAuthBegin::DeviceCode(ModelDeviceCodeBegin {
        mode: ModelDeviceCodeMode::DeviceCode,
        login_id: id,
        provider,
        verification_uri,
        user_code,
        expires_in_seconds,
      }),
      Started::RedirectUrl {
        id,
        provider,
        authorize_url,
        expires_in_seconds,
      } => ModelOAuthBegin::AuthUrl(ModelAuthUrlBegin {
        mode: ModelAuthUrlMode::AuthUrl,
        login_id: id,
        provider,
        verification_uri: authorize_url,
        expires_in_seconds,
      }),
    })
  }

  /// `GET /me/model-sign-ins/{id}`.
  pub fn sign_in_state(text: String) -> Result<ModelSignInState, String> {
    decoded(&text)
  }

  /// `GET /me/models/media` and `PUT /me/models/media/{kind}`.
  pub fn media(text: String) -> Result<ModelMedia, String> {
    decoded(&text)
  }

  /// `GET /organizations/{id}/models`.
  pub fn organization(text: String) -> Result<ModelOrganization, String> {
    decoded(&text)
  }

  /// `GET /me/model-roles/{role}/models`.
  pub fn role_models(text: String) -> Result<Vec<ModelRoleModel>, String> {
    let models: Vec<RoleModelAnswer> = decoded(&text)?;
    Ok(
      models
        .into_iter()
        .map(|model| ModelRoleModel {
          provider: model.provider,
          id: model.id,
          label: model.label,
          images: model.facts.as_ref().map(|facts| facts.images),
          thinking_levels: model.facts.and_then(|facts| facts.thinking_levels),
          credential_ids: model.credential_ids,
        })
        .collect(),
    )
  }

  /// `GET /me/models/disconnect-preview`.
  pub fn disconnect_preview(text: String) -> Result<ModelDisconnectPreview, String> {
    decoded(&text)
  }

  /// `GET /spaces/{id}/model-setup`.
  pub fn setup(text: String) -> Result<ModelSetup, String> {
    decoded(&text)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_redirect_sign_in_shows_its_page_as_the_place_to_go() {
    let text = r#"{"mode":"redirect_url","id":"s1","provider":"claude","authorizeUrl":"https://claude.ai/oauth/authorize?x=1","expiresInSeconds":900}"#;
    let ModelOAuthBegin::AuthUrl(begin) = ModelsDecoder::sign_in(text.into()).unwrap() else {
      panic!("not a page");
    };
    assert_eq!(
      (begin.login_id.as_str(), begin.verification_uri.as_str()),
      ("s1", "https://claude.ai/oauth/authorize?x=1")
    );
  }

  #[test]
  fn a_listed_model_carries_what_the_catalog_knows() {
    let text = r#"[{"id":"m1","name":"Model One","facts":{"images":true,"reasoning":true,"thinkingLevels":["low","high"]}},{"id":"m2","name":"m2"}]"#;
    let listed = ModelsDecoder::listed(text.into(), "openai".into()).unwrap();
    assert_eq!((listed[0].images, listed[1].images), (Some(true), None));
    assert_eq!(
      listed[0].thinking_levels,
      Some(vec![ModelThinkingLevel::Low, ModelThinkingLevel::High])
    );
  }
}
