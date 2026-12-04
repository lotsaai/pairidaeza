//! The `memory` namespace document: the memory providers, the connection the account made, and the shared memory documents.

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

/// The memory connection the account made.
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
}

/// A shared memory document.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryDoc {
  /// The document's id.
  pub id: String,
  /// Where it is kept.
  pub path: String,
  /// Its text.
  pub content: String,
  /// Its revision.
  pub revision: u64,
}

/// Everything the memory settings page shows and saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryState {
  /// The memory providers.
  pub providers: Vec<MemoryProvider>,
  /// The connection, if there is one.
  pub config: Option<MemoryConfig>,
  /// The space's shared memory documents.
  pub docs: Vec<MemoryDoc>,
}

/// The `memory` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: MemoryState,
}

/// Decodes the memory document a save answers with.
#[module]
pub struct MemoryDecoder;

#[module]
impl MemoryDecoder {
  /// The memory document in `text`.
  pub fn decode(text: String) -> Result<MemoryDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{MemoryDecoder, MemoryState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/memory.json");

  #[test]
  fn fixture_round_trips() {
    let state: MemoryState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = MemoryDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    MemoryDecoder::decode("{}".into()).unwrap_err();
  }
}
