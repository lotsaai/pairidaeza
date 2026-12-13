//! What the memory routes answer: the memory providers, the account's provider connection, and a space's shared memory documents.

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// Whether a bot's memory is its own or shared with the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryScope {
  /// Each bot keeps its own memory.
  Isolated,
  /// Bots share one memory.
  Shared,
}

/// How a provider's settings field is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryFieldKind {
  /// Free text.
  Text,
  /// A value kept secret.
  Secret,
  /// A web address.
  Url,
  /// One of the options.
  Select,
  /// On or off.
  Toggle,
  /// Comma-separated items.
  List,
}

/// One choice of a select field.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemorySettingsOption {
  /// What is saved when it is picked.
  pub value: String,
  /// What the field shows.
  pub label: String,
}

/// The field another field's visibility depends on.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryVisibleWhen {
  /// The controlling field's key.
  pub key: String,
  /// The value it must have; any non-empty value when absent.
  pub equals: Option<String>,
}

/// A pattern a value must match, and what to say when it does not.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemorySettingsCheck {
  /// The regular expression.
  pub pattern: String,
  /// The message when the value does not match.
  pub message: String,
}

/// One field of a provider's settings form.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemorySettingsField {
  /// The setting's key.
  pub key: String,
  /// The label the form shows.
  pub label: String,
  /// How the field is entered.
  pub kind: MemoryFieldKind,
  /// The field must have a value.
  pub required: bool,
  /// The choices of a select field.
  pub options: Option<Vec<MemorySettingsOption>>,
  /// The value a new connection starts with.
  pub default: Option<String>,
  /// The hint shown in an empty field.
  pub placeholder: Option<String>,
  /// A note under the field.
  pub description: Option<String>,
  /// The field sits under the advanced settings.
  pub advanced: Option<bool>,
  /// The field shows only while another field has a value.
  pub visible_when: Option<MemoryVisibleWhen>,
  /// The shortest value.
  pub min_length: Option<u32>,
  /// The longest value.
  pub max_length: Option<u32>,
  /// Patterns the value must match.
  pub checks: Option<Vec<MemorySettingsCheck>>,
  /// The message when a required field is empty.
  pub required_message: Option<String>,
  /// Changing the field drops the saved secrets.
  pub scopes_secrets: Option<bool>,
}

/// A memory provider and the settings it takes.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryProvider {
  /// The provider's id.
  pub id: String,
  /// The provider's name.
  pub display_name: String,
  /// The settings form's fields.
  pub fields: Vec<MemorySettingsField>,
}

/// A memory provider connection, without its secrets.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryConfig {
  /// The connected provider's id.
  pub provider: String,
  /// The saved settings, never the secrets.
  pub settings: BTreeMap<String, String>,
  /// Whether new bots keep their own memory or share it.
  pub default_memory_scope: MemoryScope,
  /// One line naming the connection.
  pub connection_label: String,
  /// When it was last saved.
  pub updated_at: String,
}

/// The connection of one copy, none when nothing is connected.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryConnection {
  /// The connection.
  pub config: Option<MemoryConfig>,
}

/// One of a space's shared memory documents.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryDoc {
  /// The document's id.
  pub id: String,
  /// Where it is kept.
  pub path: String,
  /// Its text.
  pub content: String,
  /// How many times it was saved.
  pub revision: u64,
  /// When it was last saved.
  pub updated_at: String,
}

/// Decodes what the memory routes answer.
#[module]
pub struct MemoryDecoder;

#[module]
impl MemoryDecoder {
  /// The memory providers.
  pub fn providers(text: String) -> Result<Vec<MemoryProvider>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A copy's connection, or none.
  pub fn connection(text: String) -> Result<MemoryConnection, String> {
    let config: Option<MemoryConfig> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(MemoryConnection { config })
  }

  /// A saved connection.
  pub fn config(text: String) -> Result<MemoryConfig, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A space's shared memory documents.
  pub fn docs(text: String) -> Result<Vec<MemoryDoc>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A saved document.
  pub fn doc(text: String) -> Result<MemoryDoc, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::MemoryDecoder;

  #[test]
  fn nothing_connected_decodes_as_no_connection() {
    assert_eq!(MemoryDecoder::connection("null".into()).unwrap().config, None);
    let connected = MemoryDecoder::connection(
      r#"{"provider":"mnemoverse","settings":{},"defaultMemoryScope":"shared","connectionLabel":"Mnemoverse","updatedAt":"2026-12-14T00:00:00Z"}"#
        .into(),
    )
    .unwrap();
    assert_eq!(connected.config.unwrap().provider, "mnemoverse");
  }
}
