//! The caller's own account as the account routes answer it: their name, preferences, trusted sites, API keys, MCP clients, the
//! export token and what an import made.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::from_str;

use super::workspace::BotAvatarSet;

/// How the app is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
  /// Follows the system.
  System,
  /// Light.
  Light,
  /// Dark.
  Dark,
}

/// How the sidebar lists chats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SidebarDensity {
  /// Rows with previews and times.
  Comfortable,
  /// Rows with a status line only.
  Compact,
}

/// The caller's preferences (`/api/v1/me/preferences`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
  /// How the app is coloured.
  pub appearance: Appearance,
  /// The avatar collection new bots wear.
  pub bot_avatar_set: BotAvatarSet,
  /// How the sidebar lists chats.
  pub sidebar_density: SidebarDensity,
  /// The app language's code, such as `en` or `pt-BR`.
  pub language: String,
  /// The IANA time zone dates show in; none until the person picks one.
  pub timezone: Option<String>,
  /// Enter sends a message; Shift+Enter breaks the line.
  pub send_with_enter: bool,
  /// The composer offers a model picker.
  pub composer_model_picker: bool,
  /// Replies appear as they are written.
  pub stream_replies: bool,
  /// Chats show the tools bots use and their thinking.
  pub show_tool_activity: bool,
  /// Chats load images from the web without asking.
  pub load_web_images: bool,
  /// The desktop app plays a sound for alerts that need attention.
  pub notification_sounds: bool,
  /// Calls transcribe without a language hint.
  pub call_auto_language: bool,
  /// The Labs features the caller turned on, in the order Labs lists them.
  pub labs: Vec<LabFeature>,
}

/// A finished feature each person opts into from Settings > Labs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
pub enum LabFeature {
  /// Mail.
  #[prop(rename = "mail")]
  #[serde(rename = "mail")]
  Mail,
  /// Calendar.
  #[prop(rename = "calendar")]
  #[serde(rename = "calendar")]
  Calendar,
  /// Tasks.
  #[prop(rename = "board")]
  #[serde(rename = "board")]
  Board,
  /// CRM.
  #[prop(rename = "collections")]
  #[serde(rename = "collections")]
  Collections,
  /// Short texts.
  #[prop(rename = "brief_updates")]
  #[serde(rename = "brief_updates")]
  BriefUpdates,
}

/// The caller's name and email (`/api/v1/me/profile`).
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
  /// The name they chose, else their identity provider's.
  pub name: String,
  /// Their email address.
  pub email: String,
}

/// One of the caller's API keys, without the key.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiKey {
  /// Key identifier.
  pub id: String,
  /// What the caller named it.
  pub name: String,
  /// The key's first characters.
  pub start: String,
  /// When it was last used, RFC 3339; none when never.
  pub last_used_at: Option<String>,
  /// When it was made, RFC 3339.
  pub created_at: String,
}

/// A key just made, with the key: the only answer that holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatedApiKey {
  /// Key identifier.
  pub id: String,
  /// What the caller named it.
  pub name: String,
  /// The key's first characters.
  pub start: String,
  /// When it was last used; none for a new key.
  pub last_used_at: Option<String>,
  /// When it was made, RFC 3339.
  pub created_at: String,
  /// The key.
  pub key: String,
}

/// An MCP client that acts for the caller.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpClient {
  /// Client identifier.
  pub id: String,
  /// What the client calls itself; none when it gave no name.
  pub label: Option<String>,
}

/// A space an import made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportedSpace {
  /// Space identifier.
  pub id: String,
  /// Its name.
  pub name: String,
}

/// What an import made.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportResult {
  /// The spaces made.
  pub spaces: Vec<ImportedSpace>,
}

/// A one-time token that downloads the caller's data export.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportToken {
  /// The token.
  pub token: String,
}

/// Decodes what the account routes answer.
#[module]
pub struct AccountDecoder;

#[module]
impl AccountDecoder {
  /// The caller's preferences.
  pub fn preferences(text: String) -> Result<Preferences, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The caller's name and email.
  pub fn profile(text: String) -> Result<Profile, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The sites the caller trusts.
  pub fn trusted_sites(text: String) -> Result<Vec<String>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The caller's API keys.
  pub fn api_keys(text: String) -> Result<Vec<ApiKey>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// A key just made.
  pub fn created_api_key(text: String) -> Result<CreatedApiKey, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// The MCP clients that act for the caller.
  pub fn mcp_clients(text: String) -> Result<Vec<McpClient>, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// An export token.
  pub fn export_token(text: String) -> Result<ExportToken, String> {
    from_str(&text).map_err(|e| e.to_string())
  }

  /// What an import made.
  pub fn import_result(text: String) -> Result<ImportResult, String> {
    from_str(&text).map_err(|e| e.to_string())
  }
}
