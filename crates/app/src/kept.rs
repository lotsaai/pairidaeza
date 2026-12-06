//! UI state the app keeps in its storage across launches, decoded from what was saved.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::record::StringRecord;

/// Row size in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SidebarDensity {
  /// Previews and times.
  Comfortable,
  /// A status line only.
  Compact,
}

/// How the artifacts page lists files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArtifactsViewMode {
  /// Tiles.
  Grid,
  /// Rows.
  List,
}

/// The tab the bot details show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelTab {
  /// The bot's settings.
  Settings,
  /// Its routines.
  Routines,
  /// Its pages.
  Pages,
  /// Its computer.
  Computer,
}

/// The panel a chat was last shown with.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPanel {
  /// The bot whose details were open.
  pub bot_id: String,
  /// The tab they showed.
  pub tab: PanelTab,
  /// The routine open in the Routines tab, if any.
  pub routine_id: Option<String>,
}

/// Decodes UI state the app saved: what does not decode is an error, and the caller keeps its initial value.
#[module]
pub struct Kept;

#[module]
impl Kept {
  /// The saved sidebar row size.
  pub fn sidebar_density(text: String) -> Result<SidebarDensity, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A saved on/off setting.
  pub fn flag(text: String) -> Result<bool, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// Saved keys, such as the sidebar's folded groups.
  pub fn keys(text: String) -> Result<Vec<String>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A saved identifier, such as the organization in use.
  pub fn text(text: String) -> Result<String, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// The saved artifacts view.
  pub fn artifacts_view_mode(text: String) -> Result<ArtifactsViewMode, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// The panel each chat was last shown with, by chat id.
  pub fn chat_panels(text: String) -> Result<StringRecord<KeptPanel>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{ArtifactsViewMode, Kept, PanelTab, SidebarDensity};

  #[test]
  fn decodes_what_the_app_saves_and_refuses_other_shapes() {
    assert_eq!(Kept::sidebar_density("\"compact\"".into()), Ok(SidebarDensity::Compact));
    assert_eq!(Kept::artifacts_view_mode("\"list\"".into()), Ok(ArtifactsViewMode::List));
    assert_eq!(Kept::flag("true".into()), Ok(true));
    assert_eq!(Kept::keys("[\"a\",\"b\"]".into()), Ok(vec!["a".to_owned(), "b".to_owned()]));
    let panels = Kept::chat_panels(r#"{"chat":{"botId":"bot","tab":"routines","routineId":null}}"#.into()).unwrap();
    assert_eq!(panels.0["chat"].tab, PanelTab::Routines);
    Kept::sidebar_density("\"huge\"".into()).unwrap_err();
    Kept::keys("[1]".into()).unwrap_err();
    Kept::chat_panels(r#"{"chat":{"botId":"bot","tab":"routines","extra":1}}"#.into()).unwrap_err();
  }
}
