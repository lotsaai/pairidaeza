//! The workspace load: the signed-in user and every namespace's document, decoded in one piece.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::documents::{
  ApprovalsDocument, ComputerDocument, IntegrationsDocument, MemoryDocument, ModelsDocument, TemplatesDocument, UsageDocument,
  VaultDocument, VoiceDocument, WorkspaceDocument,
};

/// The signed-in user, as the provider verified them.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct User {
  /// The provider's subject.
  pub id: String,
  /// Display name.
  pub name: String,
  /// Email address.
  pub email: String,
  /// The provider verified the email address.
  pub email_verified: bool,
  /// Profile picture URL.
  #[serde(default)]
  pub picture: Option<String>,
  /// Preferred username.
  #[serde(default)]
  pub username: Option<String>,
  /// Given name.
  #[serde(default)]
  pub given_name: Option<String>,
  /// Family name.
  #[serde(default)]
  pub family_name: Option<String>,
  /// Preferred locale.
  #[serde(default)]
  pub locale: Option<String>,
}

/// Every namespace's document.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Documents {
  /// Chats, messages, spaces, routines and the rest of the workspace.
  pub workspace: WorkspaceDocument,
  /// Model providers, connections and roles.
  pub models: ModelsDocument,
  /// Voice settings.
  pub voice: VoiceDocument,
  /// Memory settings.
  pub memory: MemoryDocument,
  /// The vault.
  pub vault: VaultDocument,
  /// Usage and plans.
  pub usage: UsageDocument,
  /// Computers.
  pub computer: ComputerDocument,
  /// Approvals.
  pub approvals: ApprovalsDocument,
  /// Connected apps and plugins.
  pub integrations: IntegrationsDocument,
  /// Bot templates.
  pub templates: TemplatesDocument,
}

/// The workspace load's answer.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bootstrap {
  /// The signed-in user.
  pub user: User,
  /// Every namespace's document.
  pub documents: Documents,
}

/// Decodes the workspace load.
#[module]
pub struct Decode;

#[module]
impl Decode {
  /// The workspace load's answer, decoded whole: one malformed document refuses it all.
  pub fn bootstrap(text: String) -> Result<Bootstrap, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}
