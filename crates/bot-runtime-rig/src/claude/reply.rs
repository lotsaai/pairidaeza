//! Claude's replies with the tool-name prefix the requests add taken off again (OMP `providers/anthropic-identity.ts:162-167`,
//! `providers/anthropic.ts:2454-2461`), so Rig sees the names of the tools it offered.

use std::mem;

use futures_util::{StreamExt, stream};
use rig_core::http_client::{BoxedStream, Bytes, LazyBody};
use serde_json::Value;

/// What the requests put before the name of each of Rig's tools.
pub(super) const TOOL_PREFIX: char = '_';

/// Whether `haystack` holds `needle`, which is not empty.
pub(super) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
  !needle.is_empty() && haystack.windows(needle.len()).any(|window| window == needle)
}

/// Takes one prefix off the name of `block` when it is a tool call; answers whether it did.
fn unprefix(block: &mut Value) -> bool {
  if block.get("type").and_then(Value::as_str) != Some("tool_use") {
    return false;
  }
  let Some(Value::String(name)) = block.get_mut("name") else {
    return false;
  };
  match name.strip_prefix(TOOL_PREFIX) {
    Some(unprefixed) => {
      *name = unprefixed.to_owned();
      true
    }
    None => false,
  }
}

/// A whole reply's `content` with its tool calls' names unprefixed; any other body as it came.
fn unprefixed_reply(body: Bytes) -> Bytes {
  if !contains(&body, b"tool_use") {
    return body;
  }
  let Ok(mut reply) = serde_json::from_slice::<Value>(&body) else {
    return body;
  };
  let Some(Value::Array(content)) = reply.get_mut("content") else {
    return body;
  };
  let mut changed = false;
  for block in content {
    changed |= unprefix(block);
  }
  if !changed {
    return body;
  }
  serde_json::to_vec(&reply).map_or(body, Bytes::from)
}

/// A whole reply's body, unprefixed once read.
pub(super) fn unprefixed_body(body: LazyBody) -> LazyBody {
  Box::pin(async move { body.await.map(unprefixed_reply) })
}

/// A streamed reply's event `line` with the tool call it starts unprefixed; `None` when it starts none or needs no change.
fn unprefixed_line(line: &[u8]) -> Option<Vec<u8>> {
  let data = line.strip_prefix(b"data:")?;
  if !contains(data, b"content_block_start") {
    return None;
  }
  let mut event: Value = serde_json::from_slice(data).ok()?;
  if !unprefix(event.get_mut("content_block")?) {
    return None;
  }
  let mut rewritten = b"data: ".to_vec();
  serde_json::to_writer(&mut rewritten, &event).ok()?;
  Some(rewritten)
}

/// The lines of a streamed reply as they arrive: complete ones go on, rewritten where they start a tool call; a partial one waits
/// for the rest of it.
#[derive(Debug, Default)]
struct Lines {
  partial: Vec<u8>,
}

impl Lines {
  /// The complete lines `chunk` ends, with what came before it.
  fn push(&mut self, chunk: &[u8]) -> Bytes {
    self.partial.extend_from_slice(chunk);
    let Some(end) = self.partial.iter().rposition(|byte| *byte == b'\n') else {
      return Bytes::new();
    };
    let rest = self.partial.split_off(end.saturating_add(1));
    Self::unprefixed(mem::replace(&mut self.partial, rest))
  }

  /// Whatever is left once the reply ended.
  fn finish(&mut self) -> Bytes {
    Self::unprefixed(mem::take(&mut self.partial))
  }

  fn unprefixed(lines: Vec<u8>) -> Bytes {
    if !contains(&lines, b"tool_use") {
      return Bytes::from(lines);
    }
    let mut out = Vec::with_capacity(lines.len());
    for line in lines.split_inclusive(|byte| *byte == b'\n') {
      let (text, end): (&[u8], &[u8]) = match line.strip_suffix(b"\n") {
        Some(text) => (text, b"\n"),
        None => (line, &[]),
      };
      match unprefixed_line(text) {
        Some(rewritten) => {
          out.extend_from_slice(&rewritten);
          out.extend_from_slice(end);
        }
        None => out.extend_from_slice(line),
      }
    }
    Bytes::from(out)
  }
}

/// A streamed reply with the tool calls it starts unprefixed.
pub(super) fn unprefixed_events(events: BoxedStream) -> BoxedStream {
  Box::pin(stream::unfold(Some((events, Lines::default())), |state| async move {
    let (mut events, mut lines) = state?;
    loop {
      match events.next().await {
        Some(Ok(chunk)) => {
          let ready = lines.push(&chunk);
          if !ready.is_empty() {
            return Some((Ok(ready), Some((events, lines))));
          }
        }
        Some(Err(error)) => return Some((Err(error), Some((events, lines)))),
        None => {
          let rest = lines.finish();
          return (!rest.is_empty()).then_some((Ok(rest), None));
        }
      }
    }
  }))
}

#[cfg(test)]
mod tests {
  use futures_util::TryStreamExt;
  use rig_core::http_client::Error as HttpError;
  use serde_json::json;

  use super::*;

  #[test]
  fn a_whole_replys_tool_calls_lose_one_prefix() {
    let body = json!({ "content": [
      { "type": "text", "text": "_kept" },
      { "type": "tool_use", "id": "t1", "name": "_lookup", "input": {} },
      { "type": "tool_use", "id": "t2", "name": "__private", "input": {} },
    ] });

    let reply: Value = serde_json::from_slice(&unprefixed_reply(Bytes::from(body.to_string()))).expect("json");

    let names: Vec<&str> = reply["content"]
      .as_array()
      .expect("content")
      .iter()
      .filter_map(|block| block["name"].as_str())
      .collect();
    assert_eq!(
      (names, reply["content"][0]["text"].as_str()),
      (vec!["lookup", "_private"], Some("_kept"))
    );
  }

  #[tokio::test]
  async fn a_streamed_tool_call_split_across_chunks_loses_one_prefix() {
    let events = concat!(
      "event: content_block_start\n",
      "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"_lookup\",\"input\":{}}}\n",
      "\n",
      "event: content_block_delta\n",
      "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"q\\\":\\\"_x\\\"}\"}}\n",
      "\n",
    );
    let (head, tail) = events.split_at(70);
    let chunks = stream::iter([Ok::<_, HttpError>(Bytes::from(head)), Ok(Bytes::from(tail))]);

    let out: Vec<Bytes> = unprefixed_events(Box::pin(chunks)).try_collect().await.expect("stream");

    let out = String::from_utf8(out.concat()).expect("text");
    let start: Value = serde_json::from_str(out.lines().nth(1).and_then(|line| line.strip_prefix("data: ")).expect("start")).expect("json");
    assert_eq!(start["content_block"]["name"], "lookup");
    assert!(
      out.ends_with(&events[events.find("event: content_block_delta").expect("delta")..]),
      "{out}"
    );
  }
}
