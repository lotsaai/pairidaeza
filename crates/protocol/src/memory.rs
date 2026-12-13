//! HTTP representations of a space's shared memory documents and of a person's memory provider connection.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::MemoryScope;

/// The document every space keeps; it can be edited, never deleted (rakazo `MEMORY_INDEX_PATH`).
pub const MEMORY_INDEX_PATH: &str = "MEMORY.md";

/// The most bytes a memory document holds.
pub const MEMORY_DOCUMENT_MAX: u64 = 262_144;

/// The most characters a setting's value or a credential has.
pub const MEMORY_SETTING_MAX: u64 = 4096;

/// Whether the document at `path` can be deleted: every one but the index (rakazo `isDeletableMemoryDocument`).
#[must_use]
pub fn memory_document_deletable(path: &str) -> bool {
  path != MEMORY_INDEX_PATH
}

/// One of a space's shared memory documents.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryDocument {
  /// The document's identifier.
  pub id: String,
  /// Where it is kept, such as `MEMORY.md`.
  pub path: String,
  /// Its text.
  pub content: String,
  /// How many times it was saved.
  pub revision: i64,
  /// When it was last saved.
  pub updated_at: String,
}

/// A new text for a memory document.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveMemoryDocument {
  /// The text.
  #[validate(length(max = MEMORY_DOCUMENT_MAX))]
  pub content: String,
  /// The revision the text was edited from; a save from any other is refused.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(range(min = 1))]
  pub expected_revision: Option<i64>,
}

/// How a provider's settings field is entered.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemorySettingsOption {
  /// What is saved when it is picked.
  pub value: String,
  /// What the field shows.
  pub label: String,
}

/// The field another field's visibility depends on.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryVisibleWhen {
  /// The controlling field's key.
  pub key: String,
  /// The value it must have; any non-empty value when absent.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub equals: Option<String>,
}

/// A pattern a value must match, and what to say when it does not.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemorySettingsCheck {
  /// The regular expression, as JavaScript reads it.
  pub pattern: String,
  /// The message when the value does not match.
  pub message: String,
}

/// One field of a provider's settings form (rakazo `ProviderSettingsField`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub options: Option<Vec<MemorySettingsOption>>,
  /// The value a new connection starts with.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default: Option<String>,
  /// The hint shown in an empty field.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub placeholder: Option<String>,
  /// A note under the field.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  /// The field sits under the advanced settings.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub advanced: Option<bool>,
  /// The field shows only while another field has a value.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub visible_when: Option<MemoryVisibleWhen>,
  /// The shortest value.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub min_length: Option<u32>,
  /// The longest value.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_length: Option<u32>,
  /// Patterns the value must match.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub checks: Option<Vec<MemorySettingsCheck>>,
  /// The message when a required field is empty.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub required_message: Option<String>,
  /// Changing the field drops the saved secrets.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub scopes_secrets: Option<bool>,
}

/// A memory provider and the settings it takes (rakazo `MemoryProviderDescriptor`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryProvider {
  /// The provider's id.
  pub id: String,
  /// The provider's name.
  pub display_name: String,
  /// The settings form's fields.
  pub fields: Vec<MemorySettingsField>,
}

/// A memory provider connection, without its secrets (rakazo `SpaceMemoryConfig`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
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

/// A provider to connect, with its settings and secrets.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectMemoryProvider {
  /// The provider's id.
  #[validate(length(min = 1, max = 64))]
  pub provider: String,
  /// The settings the form shows.
  pub settings: BTreeMap<String, String>,
  /// The secrets.
  pub credentials: BTreeMap<String, String>,
  /// Whether new bots keep their own memory or share it.
  #[serde(default = "isolated")]
  pub default_memory_scope: MemoryScope,
}

/// The default of a new connection's memory scope.
const fn isolated() -> MemoryScope {
  MemoryScope::Isolated
}

/// New settings for the connected provider; secrets left out or empty keep the stored ones.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateMemoryProvider {
  /// The settings the form shows.
  pub settings: BTreeMap<String, String>,
  /// The secrets entered.
  #[serde(default)]
  pub credentials: BTreeMap<String, String>,
}

/// A connection's new default memory scope.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetMemoryScope {
  /// Whether new bots keep their own memory or share it.
  pub default_memory_scope: MemoryScope,
}
