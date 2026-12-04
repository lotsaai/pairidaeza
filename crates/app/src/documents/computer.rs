//! The `computer` namespace document: the sandbox providers, this account's devices and the Space's cloud computers.

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::record::StringRecord;

/// How a provider's field is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ComputerFieldKind {
  /// Free text.
  Text,
  /// A value kept secret.
  Secret,
  /// A web address.
  Url,
  /// One of the options.
  Select,
}

/// How much a cloud computer can do; larger sizes use computer hours faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ComputerSize {
  /// The base size.
  Standard,
  /// Larger.
  Large,
  /// Largest.
  Xlarge,
}

/// Whom a cloud computer belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloudComputerScope {
  /// Shared by the Space.
  Team,
  /// One bot's own.
  Dedicated,
}

/// One choice of a select field.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerFieldOption {
  /// What is saved when it is picked.
  pub value: String,
  /// What the field shows.
  pub label: String,
}

/// One field of a provider's settings.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerProviderField {
  /// The setting's key.
  pub key: String,
  /// The label the form shows.
  pub label: String,
  /// How the field is entered.
  pub kind: ComputerFieldKind,
  /// The field must have a value.
  pub required: bool,
  /// The choices of a select field.
  pub options: Option<Vec<ComputerFieldOption>>,
}

/// What a provider can do.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerCapabilities {
  /// An account can use its own provider.
  pub per_account: bool,
}

/// A sandbox provider and the settings it takes.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerProvider {
  /// The provider's id.
  pub id: String,
  /// The provider's name.
  pub display_name: String,
  /// The settings form's fields.
  pub fields: Vec<ComputerProviderField>,
  /// What the provider can do.
  pub capabilities: ComputerCapabilities,
}

/// The provider chosen for a scope and what was saved for it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerProviderConfig {
  /// The chosen provider's id, or `default`.
  pub provider: String,
  /// The provider `default` stands for.
  pub default_provider: String,
  /// The saved settings, never the secrets.
  pub values: BTreeMap<String, String>,
  /// Which secrets are saved, by field key.
  pub saved_secrets: StringRecord<bool>,
}

/// A computer paired to the account.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerDevice {
  /// The device's id.
  pub id: String,
  /// The device's name.
  pub name: String,
  /// The device is online.
  pub connected: bool,
  /// Bots may use it in this Space.
  pub bound: bool,
}

/// A cloud computer of the Space.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudComputer {
  /// The computer's id.
  pub id: String,
  /// Whom it belongs to.
  pub scope: CloudComputerScope,
  /// The bot a dedicated computer belongs to.
  pub bot_name: Option<String>,
  /// The size it starts at next.
  pub size: ComputerSize,
  /// The size saved on the server.
  pub saved_size: ComputerSize,
}

/// Everything the Computer settings page shows and saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputerState {
  /// The deployment's sandbox provider; `none` or empty means computers are off.
  pub sandbox_provider: String,
  /// The user may set the deployment's provider.
  pub can_configure_computers: bool,
  /// The computer settings are on.
  pub computer_settings_enabled: bool,
  /// The sandbox providers.
  pub providers: Vec<ComputerProvider>,
  /// The deployment's provider settings.
  pub deployment: ComputerProviderConfig,
  /// The account's provider settings.
  pub account: ComputerProviderConfig,
  /// This window can offer the switch that lets bots use this computer.
  pub this_computer: bool,
  /// Bots may use this computer.
  pub allowed: bool,
  /// The server is reached over plain HTTP.
  pub plain_http: bool,
  /// The computers paired to the account.
  pub devices: Vec<ComputerDevice>,
  /// The Space's cloud computers.
  pub cloud_computers: Vec<CloudComputer>,
  /// The sizes the plan includes.
  pub available_sizes: Vec<ComputerSize>,
  /// The user may manage the Space's computers.
  pub can_manage: bool,
}

/// The `computer` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComputerDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: ComputerState,
}

/// Decodes the computer document a save answers with.
#[module]
pub struct ComputerDecoder;

#[module]
impl ComputerDecoder {
  /// The computer document in `text`.
  pub fn decode(text: String) -> Result<ComputerDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{ComputerDecoder, ComputerState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/computer.json");

  #[test]
  fn fixture_round_trips() {
    let state: ComputerState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = ComputerDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    ComputerDecoder::decode("{}".into()).unwrap_err();
  }
}
