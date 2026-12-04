//! The `templates` namespace document: the bot template listings, decoded from the server's JSON.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// A bot template listing a user can start a bot from.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotTemplate {
  /// The listing's identity in its URL.
  pub slug: String,
  /// The template's display name.
  pub name: String,
  /// The category the listing is filed under.
  pub category: String,
  /// The names of the integrations the template uses.
  pub integrations: Vec<String>,
  /// The prompt the bot starts with.
  pub prompt: String,
  /// Who contributed the template, when known.
  pub contributor: Option<String>,
  /// Where the listing is published.
  pub url: String,
}

/// The templates namespace's state.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplatesState {
  /// Every listed template.
  pub templates: Vec<BotTemplate>,
}

/// The templates namespace's state at a revision.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplatesDocument {
  /// The revision of the state.
  pub revision: u64,
  /// The state.
  pub state: TemplatesState,
}

/// Decodes the templates namespace's document from the server's JSON.
#[module]
pub struct TemplatesDecoder;

#[module]
impl TemplatesDecoder {
  /// Decodes `text` as a templates document.
  pub fn decode(text: String) -> Result<TemplatesDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/templates.json");

  #[test]
  fn fixture_round_trips() {
    let state: TemplatesState = serde_json::from_str(FIXTURE).unwrap();
    let document = TemplatesDocument { revision: 1, state };
    let text = serde_json::to_string(&document).unwrap();
    assert_eq!(TemplatesDecoder::decode(text).unwrap(), document);
  }
}
