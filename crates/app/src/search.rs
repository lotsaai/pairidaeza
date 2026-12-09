//! A space's message search as `/api/v1/spaces/{id}/search` answers.

use nsh_core::prelude::*;
use serde::Deserialize;

/// A message that matches a search.
#[derive(Debug, Clone, PartialEq, JsObject, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, JsObject, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchResults {
  /// The matches, best first.
  pub hits: Vec<SearchHit>,
}

/// Decodes what the search endpoint answers with.
#[module]
pub struct SearchDecoder;

#[module]
impl SearchDecoder {
  /// Decodes `text` as a search's results (`GET /api/v1/spaces/{id}/search`).
  pub fn results(text: String) -> Result<SearchResults, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;

  #[test]
  fn results_decode_in_order_and_refuse_unknown_fields() {
    let hit = |id: &str| json!({ "threadId": "launch", "messageId": id, "snippet": "…seat math confuses people…", "createdAt": "2026-12-09T10:00:00Z" });
    let results = SearchDecoder::results(json!({ "hits": [hit("m2"), hit("m1")] }).to_string()).unwrap();
    let ids: Vec<&str> = results.hits.iter().map(|hit| hit.message_id.as_str()).collect();
    assert_eq!(ids, ["m2", "m1"]);
    let mut extra = hit("m1");
    extra["kind"] = json!("message");
    SearchDecoder::results(json!({ "hits": [extra] }).to_string()).unwrap_err();
  }
}
