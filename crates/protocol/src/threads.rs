//! HTTP representations of the sidebar: a user's chats, group chats and sections.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::{Validate, ValidationError};

/// A group chat holds at most this many bots.
pub const GROUP_BOTS_MAX: u64 = 10;

/// A conversation with one bot, or a group chat of several, as one user's sidebar shows it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chat {
  /// Chat identifier; a bot's own chat has the bot's id.
  pub id: String,
  /// One bot, or a group chat's bots in order.
  pub bot_ids: Vec<String>,
  /// The bot's name, or the group's.
  pub title: String,
  /// What the latest message with words says, shortened; empty while the chat has none.
  pub preview: String,
  /// When that message was written, as an RFC 3339 timestamp; empty while the chat has none.
  pub time: String,
  /// The space the chat belongs to.
  pub space_id: String,
  /// Kept at the top of the list.
  pub pinned: bool,
  /// Has lines the user has not read.
  pub unread: bool,
  /// Out of the list, in Archived.
  pub archived: bool,
  /// The user's section, or none.
  pub section_id: Option<String>,
  /// Wake time in milliseconds since the epoch: out of the list until then.
  pub snoozed_until: Option<u64>,
  /// The message the chat was marked unread from.
  pub unread_marker: Option<String>,
}

/// A user's named group of chats in one space's part of their sidebar.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Section {
  /// Section identifier.
  pub id: String,
  /// The space whose sidebar lists it.
  pub space_id: String,
  /// The name the user gave it.
  pub name: String,
}

/// A new group chat: a name and 2–10 distinct bots of one space.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateGroup {
  /// The space the group belongs to.
  pub space_id: String,
  /// Display name, trimmed.
  #[validate(length(min = 1, max = 80))]
  pub name: String,
  /// The bots, in order.
  #[validate(length(min = 2, max = GROUP_BOTS_MAX), custom(function = distinct))]
  pub bot_ids: Vec<String>,
}

/// A bot joining a group chat.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinGroup {
  /// The bot to add.
  pub bot_id: String,
}

/// Fields to change in one user's chat state. Omitted fields retain their values.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatState {
  /// Kept at the top of the list.
  pub pinned: Option<bool>,
  /// Out of the list, in Archived.
  pub archived: Option<bool>,
  /// Has lines the user has not read.
  pub unread: Option<bool>,
  /// The message the chat was marked unread from; null clears it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<String>, nullable)]
  pub unread_marker: Option<Option<String>>,
  /// Wake time in milliseconds since the epoch; null clears it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<u64>, nullable)]
  pub snoozed_until: Option<Option<u64>>,
  /// One of the user's sections in the chat's space; null clears it.
  #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
  #[schema(value_type = Option<String>, nullable)]
  pub section_id: Option<Option<String>>,
}

/// A field that is present, null or not, as opposed to one left out: `Some(None)` for null, `None` when absent.
pub(crate) fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
{
  Option::<T>::deserialize(deserializer).map(Some)
}

/// The user's order of chats: each listed chat takes the position of its place in the list.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatOrder {
  /// Chat identifiers, first to last.
  #[validate(custom(function = distinct))]
  pub chat_ids: Vec<String>,
}

/// A new section in one space's part of the user's sidebar.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSection {
  /// The space whose sidebar lists it.
  pub space_id: String,
  /// Display name, trimmed.
  #[validate(length(min = 1, max = 60))]
  pub name: String,
}

/// A new name for a section.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenameSection {
  /// Display name, trimmed.
  #[validate(length(min = 1, max = 60))]
  pub name: String,
}

fn distinct(ids: &[String]) -> Result<(), ValidationError> {
  let mut seen = HashSet::with_capacity(ids.len());
  if ids.iter().all(|id| seen.insert(id)) {
    Ok(())
  } else {
    Err(ValidationError::new("distinct"))
  }
}

impl CreateGroup {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

impl CreateSection {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

impl RenameSection {
  /// Trims the name before validation.
  pub fn normalize(&mut self) {
    self.name = self.name.trim().to_owned();
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn group(name: &str, bot_ids: &[&str]) -> CreateGroup {
    CreateGroup {
      space_id: "space".into(),
      name: name.into(),
      bot_ids: bot_ids.iter().map(|id| (*id).into()).collect(),
    }
  }

  #[test]
  fn groups_need_a_name_and_two_to_ten_distinct_bots() {
    let mut named = group("  Launch  ", &["a", "b"]);
    named.normalize();
    assert_eq!(named.name, "Launch");
    named.validate().unwrap();
    assert!(group("Launch", &["a"]).validate().is_err());
    assert!(group("Launch", &["a", "a"]).validate().is_err());
    assert!(group("", &["a", "b"]).validate().is_err());
    assert!(group(&"x".repeat(81), &["a", "b"]).validate().is_err());
    let eleven: Vec<String> = (0..11).map(|n| n.to_string()).collect();
    assert!(
      group("Launch", &eleven.iter().map(String::as_str).collect::<Vec<_>>())
        .validate()
        .is_err()
    );
  }

  #[test]
  fn an_order_names_each_chat_once() {
    ChatOrder {
      chat_ids: vec!["a".into(), "b".into()],
    }
    .validate()
    .unwrap();
    assert!(
      ChatOrder {
        chat_ids: vec!["a".into(), "a".into()]
      }
      .validate()
      .is_err()
    );
  }
}
