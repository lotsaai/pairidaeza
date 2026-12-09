//! HTTP representations of searching a space's messages.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use validator::Validate;

/// A search query holds at most this many characters.
pub const SEARCH_QUERY_MAX: u64 = 200;

/// A search answers at most this many hits, and this many unless the request asks for fewer.
pub const SEARCH_HITS_MAX: u32 = 25;

/// What to search a space's messages for.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, IntoParams, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
  /// The words to find, 1 to 200 characters once trimmed. A message matches when it has every word, in any form.
  #[validate(length(min = 1, max = SEARCH_QUERY_MAX))]
  pub q: String,
  /// How many hits, 1 to 25; 25 when absent.
  #[validate(range(min = 1, max = SEARCH_HITS_MAX))]
  pub limit: Option<u32>,
}

impl SearchQuery {
  /// Trims the query before validation.
  pub fn normalize(&mut self) {
    self.q = self.q.trim().to_owned();
  }
}

/// A message that matches a search.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchHit {
  /// The chat the message is in.
  pub thread_id: String,
  /// The message.
  pub message_id: String,
  /// The message's words around the first match, at most 120 characters, with `…` where they were cut.
  pub snippet: String,
  /// When the message was written, as an RFC 3339 timestamp.
  pub created_at: String,
}

/// The messages that match a search, best match first.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchResults {
  /// The matches, best first.
  pub hits: Vec<SearchHit>,
}

#[cfg(test)]
mod tests {
  use super::*;

  fn query(q: &str, limit: Option<u32>) -> SearchQuery {
    let mut query = SearchQuery { q: q.into(), limit };
    query.normalize();
    query
  }

  #[test]
  fn a_query_holds_one_to_two_hundred_characters_once_trimmed() {
    query("  pelican  ", None).validate().unwrap();
    assert_eq!(query("  pelican  ", None).q, "pelican");
    assert!(query("   ", None).validate().is_err());
    query(&"é".repeat(200), None).validate().unwrap();
    assert!(query(&"é".repeat(201), None).validate().is_err());
  }

  #[test]
  fn a_search_answers_one_to_twenty_five_hits() {
    query("a", Some(1)).validate().unwrap();
    query("a", Some(25)).validate().unwrap();
    assert!(query("a", Some(0)).validate().is_err());
    assert!(query("a", Some(26)).validate().is_err());
  }
}
