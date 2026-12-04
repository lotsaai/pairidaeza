//! The `integrations` namespace document: apps, plugins, sources and what the user connected, decoded from the server's JSON.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::record::StringRecord;

/// The category a marketplace plugin is filed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginCategory {
  /// Productivity tools.
  Productivity,
  /// Communication tools.
  Communication,
  /// Sales and CRM.
  Sales,
  /// Marketing.
  Marketing,
  /// Finance.
  Finance,
  /// Recruiting and HR.
  People,
  /// Design.
  Design,
  /// Developer tools.
  Code,
  /// Data.
  Data,
  /// Security and operations.
  Ops,
}

/// A part of a plugin the user installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginPart {
  /// The plugin's MCP connector.
  Connector,
  /// The plugin's skills.
  Skills,
}

/// What kind of tool source a custom source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
  /// An MCP server.
  Mcp,
  /// A REST API.
  Api,
  /// A GraphQL API.
  Graphql,
}

/// An app a bot connects to: its accounts and tools.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogApp {
  /// The app's identity.
  pub id: String,
  /// The app's display name.
  pub name: String,
  /// The prefix of the app's tool names.
  pub slug: String,
  /// The names of the app's tools.
  pub tools: Vec<String>,
}

/// A skill a plugin ships.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogSkill {
  /// The skill's name.
  pub name: String,
  /// What the skill does.
  pub description: String,
  /// The skill's full text, when it was fetched.
  #[serde(default)]
  pub content: Option<String>,
}

/// An MCP server a plugin ships.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginServer {
  /// The server's name.
  pub name: String,
  /// Where the server is reached, when the plugin says.
  #[serde(default)]
  pub endpoint: Option<String>,
}

/// A plugin from the marketplace (or a repo previewed from GitHub): an MCP connector and/or skills.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogPlugin {
  /// The plugin's name.
  pub name: String,
  /// The plugin's display name.
  pub display_name: String,
  /// What the plugin does.
  pub description: String,
  /// The category the plugin is filed under, when it has one.
  pub category: Option<PluginCategory>,
  /// Where it installs from; also its identity.
  pub source: String,
  /// The skills it ships.
  pub skills: Vec<CatalogSkill>,
  /// The MCP servers it ships.
  pub servers: Vec<PluginServer>,
}

/// A remote MCP service offered as a one-step source.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogPreset {
  /// The preset's identity.
  pub id: String,
  /// The preset's display name.
  pub name: String,
  /// The URL the preset always connects to, when it has one.
  #[serde(default)]
  pub url: Option<String>,
  /// The placeholder shown when the user supplies the URL.
  #[serde(default)]
  pub url_placeholder: Option<String>,
}

/// Which parts of an installed plugin were added, and which of its servers signed in.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginInstall {
  /// The parts that were added.
  pub parts: Vec<PluginPart>,
  /// The names of the servers that signed in.
  pub signed_in: Vec<String>,
}

/// An MCP server added by URL.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpServer {
  /// The server's identity.
  pub id: String,
  /// The server's display name.
  pub name: String,
  /// Where the server is reached.
  pub endpoint: String,
}

/// A custom tool source.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolSource {
  /// The source's identity.
  pub id: String,
  /// The source's display name.
  pub name: String,
  /// What kind of source it is.
  pub kind: SourceKind,
  /// Where the source is reached.
  pub url: String,
}

/// A server the public MCP catalog lists.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DirectoryServer {
  /// The server's name.
  pub name: String,
  /// Where the server is reached.
  pub endpoint: String,
}

/// The integrations namespace's state.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntegrationsState {
  /// The apps a bot can connect to.
  pub apps: Vec<CatalogApp>,
  /// The marketplace's plugins.
  pub plugins: Vec<CatalogPlugin>,
  /// The remote MCP services offered as one-step sources.
  pub presets: Vec<CatalogPreset>,
  /// The MCP servers added by URL.
  pub servers: Vec<McpServer>,
  /// The custom tool sources.
  pub sources: Vec<ToolSource>,
  /// The repo a preview of an unknown plugin can reach.
  pub preview_fixture: Option<CatalogPlugin>,
  /// What a search of the public MCP catalog finds.
  pub mcp_directory: Vec<DirectoryServer>,
  /// Plugins the user previewed from a GitHub URL.
  pub previews: Vec<CatalogPlugin>,
  /// The ids of the connected apps.
  pub connected_ids: Vec<String>,
  /// The account labels of each connected app, by app id.
  pub accounts: StringRecord<Vec<String>>,
  /// The installed plugins, by source.
  pub installs: StringRecord<PluginInstall>,
  /// Servers a bot can use in a chat, as `botId|source|server`.
  pub assigned: Vec<String>,
}

/// The integrations namespace's state at a revision.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationsDocument {
  /// The revision of the state.
  pub revision: u64,
  /// The state.
  pub state: IntegrationsState,
}

/// Decodes the integrations namespace's document from the server's JSON.
#[module]
pub struct IntegrationsDecoder;

#[module]
impl IntegrationsDecoder {
  /// Decodes `text` as an integrations document.
  pub fn decode(text: String) -> Result<IntegrationsDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/integrations.json");

  #[test]
  fn fixture_round_trips() {
    let state: IntegrationsState = serde_json::from_str(FIXTURE).unwrap();
    let document = IntegrationsDocument { revision: 1, state };
    let text = serde_json::to_string(&document).unwrap();
    assert_eq!(IntegrationsDecoder::decode(text).unwrap(), document);
  }
}
