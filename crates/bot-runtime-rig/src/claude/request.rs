//! The HTTP client a signed-in Claude model sends through: Rig's Anthropic Messages requests rewritten into what a subscription
//! token is accepted with, as Claude Code 2.1.336 sends them (OMP `providers/anthropic-headers.ts`, `providers/anthropic.ts`),
//! and their replies with Rig's tool names restored. Every other request, the sign-in's refresh among them, goes as it came.

use std::{fmt::Write, result::Result as StdResult};

use http::{
  HeaderValue, Request, Uri,
  header::{AUTHORIZATION, CONTENT_LENGTH, USER_AGENT},
  request::Parts,
};
use rig_core::{
  http_client::{Bytes, DynHttpClient, Error as HttpError, HttpClientExt, LazyBody, MultipartForm, Response, StreamingResponse},
  wasm_compat::WasmCompatSend,
};
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use xxhash_rust::xxh64::xxh64;

use super::{
  reply::{self, TOOL_PREFIX, contains},
  version::{ADOPTED, Version, Versions},
};
use crate::{Error, Result};

/// The host of Anthropic's own API.
const HOST: &str = "api.anthropic.com";

/// The Messages endpoint's path.
const MESSAGES: &str = "/v1/messages";

/// The query Claude Code sends the Messages endpoint with.
const BETA_QUERY: &str = "beta=true";

/// The header Rig sends the key in; a subscription token goes as a bearer token instead.
const X_API_KEY: &str = "x-api-key";

/// The beta flags header.
const ANTHROPIC_BETA: &str = "anthropic-beta";

/// The app header, `cli` for Claude Code.
const X_APP: &str = "x-app";

/// Requests with tools or thinking: an agent-loop turn.
const CLAUDE_CODE_BETA: &str = "claude-code-20250219";

/// Every request with a subscription token: OAuth authenticates only with it.
const OAUTH_BETA: &str = "oauth-2025-04-20";

/// Never sent: a subscription has no long-context credit, so Anthropic answers it with a hard 429 (`anthropic-headers.ts:127-131`).
const CONTEXT_1M_BETA: &str = "context-1m-2025-08-07";

/// Requests outside the agent loop.
const SIDE_QUERY_BETA: &str = "claude-code-side-query-2026-09-29";

/// Agent-loop turns that think.
const EFFORT_BETA: &str = "effort-2025-11-24";

/// Requests outside the agent loop, with strict tools.
const STRUCTURED_OUTPUTS_BETA: &str = "structured-outputs-2025-12-15";

/// Requests with a one-hour cache breakpoint.
const EXTENDED_CACHE_TTL_BETA: &str = "extended-cache-ttl-2025-04-11";

/// Agent-loop turns: OMP keeps it on so a refusal can mint a redeemable credit.
const FALLBACK_CREDIT_BETA: &str = "fallback-credit-2026-06-01";

/// The flags every request sends after the agent-loop flag, in Claude Code's order.
const ALWAYS_BETAS: [&str; 6] = [
  OAUTH_BETA,
  "interleaved-thinking-2025-05-14",
  "context-management-2025-06-27",
  "prompt-caching-scope-2026-01-05",
  "tool-provenance-2026-10-26",
  "thinking-token-count-2026-05-13",
];

/// The flag the request diagnostics ride on, sent with every request.
const CACHE_DIAGNOSIS_BETA: &str = "cache-diagnosis-2026-04-07";

/// The opening of the billing block, the first system block.
const BILLING_PREFIX: &str = "x-anthropic-billing-header:";

/// What the billing block's version suffix is hashed with.
const SUFFIX_SALT: &str = "59cf53e54c78";

/// The UTF-16 units of the first human message the suffix is made of.
const SUFFIX_UNITS: [usize; 3] = [4, 7, 20];

/// The identity block Claude Code's CLI puts after the billing block.
const IDENTITY: &str = "You are Claude Code, Anthropic's official CLI for Claude.";

/// The seed of the billing block's `cch` checksum.
const CCH_SEED: u64 = 0x4d65_9218_e32a_3268;

/// The `cch` placeholder the checksum is written over.
const CCH_PLACEHOLDER: &[u8] = b"cch=00000";

/// The bytes the billing block starts with in the body; no message can hold them, since `system` comes after `messages`.
const BILLING_MARKER: &[u8] = br#""system":[{"type":"text","text":"x-anthropic-billing-header:"#;

/// How far past the marker the placeholder may be.
const CCH_WINDOW: usize = 150;

/// Anthropic's own tools, whose names go without the prefix.
const BUILTIN_TOOLS: [&str; 4] = ["web_search", "code_execution", "text_editor", "computer"];

/// The body's fields in Claude Code's order, `system` first among those after the messages; any other field follows, as it came.
const ORDER: [&str; 14] = [
  "model",
  "messages",
  "system",
  "tools",
  "metadata",
  "max_tokens",
  "thinking",
  "context_management",
  "compaction",
  "output_config",
  "fallbacks",
  "anthropic_beta",
  "diagnostics",
  "stream",
];

/// Rig's Anthropic transport for a subscription token: rewrites each Messages request, sends it through `http`, and sends it once
/// more with a newer Claude Code version when the server requires one.
#[derive(Clone, Debug)]
pub(crate) struct Claude {
  http: DynHttpClient,
  versions: &'static Versions,
}

impl Claude {
  /// Claude requests through `http`.
  pub(crate) fn new(http: DynHttpClient) -> Self {
    Self { http, versions: &ADOPTED }
  }

  /// Sends the Messages request of `parts` and `body` as [`call`] does, claiming the versions this process adopted.
  async fn call<T, F, Sent>(&self, parts: &Parts, body: &[u8], send: F) -> StdResult<T, HttpError>
  where
    F: Fn(Request<Bytes>) -> Sent,
    Sent: Future<Output = StdResult<T, HttpError>>,
  {
    call(self.versions, parts, body, send).await
  }
}

/// Sends the Messages request of `parts` and `body` through `send`, rewritten for the version `versions` claims now, and once more
/// for the version a too-old refusal requires, before anything of a reply was read.
async fn call<T, F, Sent>(versions: &Versions, parts: &Parts, body: &[u8], send: F) -> StdResult<T, HttpError>
where
  F: Fn(Request<Bytes>) -> Sent,
  Sent: Future<Output = StdResult<T, HttpError>>,
{
  let claimed = versions.current();
  match send(rewritten(parts, body, claimed)?).await {
    Err(refused) if refused.non_success_body().is_some_and(|refusal| versions.adopt(refusal, claimed)) => {
      send(rewritten(parts, body, versions.current())?).await
    }
    answered => answered,
  }
}

/// Whether `uri` is the Messages endpoint of Anthropic's own API.
fn is_messages(uri: &Uri) -> bool {
  uri.host() == Some(HOST) && uri.path() == MESSAGES
}

/// [`rewrite`], failing as the transport would on a request it cannot send.
fn rewritten(parts: &Parts, body: &[u8], version: Version) -> StdResult<Request<Bytes>, HttpError> {
  rewrite(parts, body, version).map_err(HttpError::permanent)
}

impl HttpClientExt for Claude {
  fn send(&self, req: Request<Bytes>) -> impl Future<Output = StdResult<Response<LazyBody>, HttpError>> + WasmCompatSend + 'static {
    let this = self.clone();
    async move {
      if !is_messages(req.uri()) {
        return this.http.send(req).await;
      }
      let (parts, body) = req.into_parts();
      let answer = this.call(&parts, &body, |request| this.http.send(request)).await?;
      Ok(answer.map(reply::unprefixed_body))
    }
  }

  fn send_multipart(
    &self,
    req: Request<MultipartForm>,
  ) -> impl Future<Output = StdResult<Response<LazyBody>, HttpError>> + WasmCompatSend + 'static {
    self.http.send_multipart(req)
  }

  async fn send_streaming(&self, req: Request<Bytes>) -> StdResult<StreamingResponse, HttpError> {
    if !is_messages(req.uri()) {
      return self.http.send_streaming(req).await;
    }
    let (parts, body) = req.into_parts();
    let answer = self.call(&parts, &body, |request| self.http.send_streaming(request)).await?;
    Ok(answer.map(reply::unprefixed_events))
  }
}

/// A system block the rewrite writes, its fields in the order the billing marker expects.
#[derive(Serialize)]
struct Text<'a> {
  r#type: &'static str,
  text: &'a str,
}

/// A system block: one of the rewrite's, or one Rig sent.
#[derive(Serialize)]
#[serde(untagged)]
enum Block<'a> {
  Written(Text<'a>),
  Given(&'a Value),
}

/// The rewritten body: Rig's fields in [`ORDER`] with `system` led by the billing and identity blocks.
struct Body<'a> {
  fields: &'a Map<String, Value>,
  system: Vec<Block<'a>>,
}

impl Serialize for Body<'_> {
  fn serialize<S: Serializer>(&self, serializer: S) -> StdResult<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(None)?;
    for name in ORDER {
      if name == "system" {
        map.serialize_entry(name, &self.system)?;
      } else if let Some(value) = self.fields.get(name) {
        map.serialize_entry(name, value)?;
      }
    }
    for (name, value) in self.fields {
      if !ORDER.contains(&name.as_str()) {
        map.serialize_entry(name, value)?;
      }
    }
    map.end()
  }
}

/// The Messages request of `parts` and `body` as Claude Code sends it claiming `version`: at `?beta=true`, its key as a bearer
/// token, Claude Code's user agent, app and beta flags, the billing and identity blocks before Rig's system prompt, Rig's tools
/// under the prefix, the fields in Claude Code's order and the billing block's checksum over the result.
fn rewrite(parts: &Parts, body: &[u8], version: Version) -> Result<Request<Bytes>> {
  let mut fields: Map<String, Value> = serde_json::from_slice(body).map_err(Error::ClaudeBody)?;
  let thinking = fields
    .get("thinking")
    .and_then(|thinking| thinking.get("type"))
    .and_then(Value::as_str)
    .is_some_and(|kind| kind != "disabled");
  let agent = thinking || fields.get("tools").and_then(Value::as_array).is_some_and(|tools| !tools.is_empty());
  let billing = billing(first_human_text(fields.get("messages")), version);
  prefix_tools(&mut fields);
  let given = fields.remove("system");
  let mut system = vec![
    Block::Written(Text {
      r#type: "text",
      text: &billing,
    }),
    Block::Written(Text {
      r#type: "text",
      text: IDENTITY,
    }),
  ];
  match &given {
    Some(Value::Array(blocks)) => system.extend(blocks.iter().map(Block::Given)),
    Some(Value::String(text)) => system.push(Block::Written(Text { r#type: "text", text })),
    _ => {}
  }
  let mut encoded = serde_json::to_vec(&Body { fields: &fields, system }).map_err(Error::ClaudeBody)?;
  attest(&mut encoded);

  let mut headers = parts.headers.clone();
  let key = headers.remove(X_API_KEY).ok_or(Error::ClaudeToken)?;
  let mut bearer = HeaderValue::from_bytes(&[&b"Bearer "[..], key.as_bytes()].concat()).map_err(Error::ClaudeHeader)?;
  bearer.set_sensitive(true);
  let given_betas = headers
    .get(ANTHROPIC_BETA)
    .map(|betas| String::from_utf8_lossy(betas.as_bytes()).into_owned());
  let betas = betas(
    agent,
    thinking,
    contains(body, br#""ttl":"1h""#),
    given_betas.as_deref().unwrap_or_default(),
  );
  headers.insert(AUTHORIZATION, bearer);
  headers.insert(ANTHROPIC_BETA, HeaderValue::from_str(&betas).map_err(Error::ClaudeHeader)?);
  headers.insert(
    USER_AGENT,
    HeaderValue::from_str(&format!("claude-cli/{version} (external, cli)")).map_err(Error::ClaudeHeader)?,
  );
  headers.insert(X_APP, HeaderValue::from_static("cli"));
  headers.remove(CONTENT_LENGTH);

  let uri = match parts.uri.query() {
    Some(_) => format!("{}&{BETA_QUERY}", parts.uri),
    None => format!("{}?{BETA_QUERY}", parts.uri),
  };
  let mut request = Request::new(Bytes::from(encoded));
  *request.method_mut() = parts.method.clone();
  *request.uri_mut() = Uri::try_from(uri).map_err(Error::ClaudeUri)?;
  *request.version_mut() = parts.version;
  *request.headers_mut() = headers;
  *request.extensions_mut() = parts.extensions.clone();
  Ok(request)
}

/// The beta flags of a request: Claude Code's for an agent-loop turn (`agent`) that may be `thinking`, or for a side query, then
/// each Rig asked for in `given` that is not among them; never the long-context flag (`anthropic-headers.ts:124-151`).
fn betas(agent: bool, thinking: bool, extended_ttl: bool, given: &str) -> String {
  let mut betas: Vec<&str> = Vec::with_capacity(16);
  if agent {
    betas.push(CLAUDE_CODE_BETA);
  }
  betas.extend(ALWAYS_BETAS);
  if agent {
    if thinking {
      betas.push(EFFORT_BETA);
    }
  } else {
    betas.extend([SIDE_QUERY_BETA, STRUCTURED_OUTPUTS_BETA]);
  }
  if extended_ttl {
    betas.push(EXTENDED_CACHE_TTL_BETA);
  }
  betas.push(CACHE_DIAGNOSIS_BETA);
  if agent {
    betas.push(FALLBACK_CREDIT_BETA);
  }
  for beta in given.split(',').map(str::trim) {
    if !beta.is_empty() && !betas.contains(&beta) {
      betas.push(beta);
    }
  }
  betas.retain(|beta| *beta != CONTEXT_1M_BETA);
  betas.join(",")
}

/// The text of the first human message among `messages`: its first text block that is not blank, or nothing when that message
/// carries only an image (`anthropic.ts:3610-3625`).
fn first_human_text(messages: Option<&Value>) -> &str {
  for message in messages.and_then(Value::as_array).into_iter().flatten() {
    if message.get("role").and_then(Value::as_str) != Some("user") {
      continue;
    }
    match message.get("content") {
      Some(Value::String(text)) if !text.trim().is_empty() => return text,
      Some(Value::Array(blocks)) => {
        let text = blocks.iter().find_map(|block| {
          (block.get("type").and_then(Value::as_str) == Some("text"))
            .then(|| block.get("text").and_then(Value::as_str))
            .flatten()
            .filter(|text| !text.trim().is_empty())
        });
        if let Some(text) = text {
          return text;
        }
        if blocks
          .iter()
          .any(|block| block.get("type").and_then(Value::as_str) == Some("image"))
        {
          return "";
        }
      }
      _ => {}
    }
  }
  ""
}

/// The billing block's text for a conversation whose first human message is `first`, claiming `version`: the version suffix is
/// the first three hex digits of a SHA-256 over the salt, that message's UTF-16 units 4, 7 and 20 (`0` past its end) and the
/// version (`anthropic.ts:466-475`). The `cch` placeholder is replaced once the body is written.
fn billing(first: &str, version: Version) -> String {
  let units: Vec<u16> = first.encode_utf16().take(21).collect();
  let mut hashed = String::from(SUFFIX_SALT);
  for at in SUFFIX_UNITS {
    match units.get(at) {
      // A lone surrogate half hashes as the replacement character, as JavaScript writes it in UTF-8.
      Some(unit) => hashed.push_str(&String::from_utf16_lossy(&[*unit])),
      None => hashed.push('0'),
    }
  }
  let _ = write!(hashed, "{version}");
  let digest = Sha256::digest(hashed.as_bytes());
  let hex = digest.iter().take(2).fold(String::with_capacity(4), |mut hex, byte| {
    let _ = write!(hex, "{byte:02x}");
    hex
  });
  let suffix = hex.get(..3).unwrap_or_default();
  format!("{BILLING_PREFIX} cc_version={version}.{suffix}; cc_entrypoint=cli; cch=00000;")
}

/// Puts the prefix before the name of each of Rig's tools in `tools`, the forced `tool_choice` and the tool calls of the history;
/// Anthropic's own tools keep their names.
fn prefix_tools(fields: &mut Map<String, Value>) {
  let prefix = |named: &mut Value| {
    if let Some(Value::String(name)) = named.get_mut("name")
      && !BUILTIN_TOOLS.contains(&name.to_ascii_lowercase().as_str())
    {
      name.insert(0, TOOL_PREFIX);
    }
  };
  if let Some(Value::Array(tools)) = fields.get_mut("tools") {
    tools.iter_mut().for_each(prefix);
  }
  if let Some(choice) = fields.get_mut("tool_choice")
    && choice.get("type").and_then(Value::as_str) == Some("tool")
  {
    prefix(choice);
  }
  if let Some(Value::Array(messages)) = fields.get_mut("messages") {
    for message in messages {
      if let Some(Value::Array(blocks)) = message.get_mut("content") {
        blocks
          .iter_mut()
          .filter(|block| block.get("type").and_then(Value::as_str) == Some("tool_use"))
          .for_each(prefix);
      }
    }
  }
}

/// Where `needle` first is in `haystack` from `from` on.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
  haystack
    .get(from..)?
    .windows(needle.len())
    .position(|window| window == needle)
    .and_then(|at| at.checked_add(from))
}

/// Writes the billing block's `cch` over its placeholder in `body`: the low 20 bits of the XXH64 of the body, placeholder in place,
/// as five hex digits (`anthropic.ts:477-499`). A body whose billing block is not where the marker says goes unattested.
fn attest(body: &mut [u8]) {
  let Some(from) = find(body, BILLING_MARKER, 0).and_then(|at| at.checked_add(BILLING_MARKER.len())) else {
    return;
  };
  let Some(at) = find(body, CCH_PLACEHOLDER, from).filter(|at| at.saturating_sub(from) <= CCH_WINDOW) else {
    return;
  };
  let digits = format!("{:05x}", xxh64(body, CCH_SEED) & 0xf_ffff);
  if let Some(slot) = body.get_mut(at.saturating_add(4)..at.saturating_add(CCH_PLACEHOLDER.len())) {
    slot.copy_from_slice(digits.as_bytes());
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Mutex;

  use http::{HeaderMap, StatusCode};
  use serde_json::json;

  use super::*;

  /// The version the requests claim before any refusal.
  fn pinned() -> Version {
    Versions::new().current()
  }

  fn parts(betas: &str) -> Parts {
    Request::post("https://api.anthropic.com/v1/messages")
      .header("x-api-key", "sk-ant-oat01-token")
      .header("anthropic-version", "2023-06-01")
      .header("anthropic-beta", betas)
      .header("content-type", "application/json")
      .body(())
      .expect("request")
      .into_parts()
      .0
  }

  fn agent_body() -> Value {
    json!({
      "model": "claude-opus-5-5",
      "max_tokens": 1024,
      "stream": true,
      "tool_choice": { "type": "tool", "name": "lookup" },
      "thinking": { "type": "enabled", "budget_tokens": 1024 },
      "system": [{ "type": "text", "text": "Be brief." }],
      "tools": [{ "name": "lookup", "input_schema": { "type": "object" } }, { "type": "web_search_20250305", "name": "web_search" }],
      "messages": [
        { "role": "user", "content": [{ "type": "text", "text": "Hello there, how are you today?" }] },
        { "role": "assistant", "content": [{ "type": "tool_use", "id": "t1", "name": "lookup", "input": {} }] },
        { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "found" }] },
      ],
    })
  }

  fn rewritten_request(betas: &str, body: &Value) -> (Request<Bytes>, Value, String) {
    let request = rewrite(&parts(betas), body.to_string().as_bytes(), pinned()).expect("rewritten");
    let text = String::from_utf8(request.body().to_vec()).expect("text");
    let json = serde_json::from_str(&text).expect("json");
    (request, json, text)
  }

  fn header<'a>(request: &'a Request<Bytes>, name: &str) -> Option<&'a str> {
    request.headers().get(name).and_then(|value| value.to_str().ok())
  }

  #[test]
  fn a_messages_request_goes_with_a_bearer_token_as_claude_code() {
    let (request, _, _) = rewritten_request("", &agent_body());

    assert_eq!(request.uri().to_string(), "https://api.anthropic.com/v1/messages?beta=true");
    assert_eq!(
      [
        header(&request, "authorization"),
        header(&request, "x-api-key"),
        header(&request, "user-agent"),
        header(&request, "x-app"),
        header(&request, "anthropic-version"),
      ],
      [
        Some("Bearer sk-ant-oat01-token"),
        None,
        Some("claude-cli/2.1.336 (external, cli)"),
        Some("cli"),
        Some("2023-06-01")
      ]
    );
  }

  #[test]
  fn an_agent_turn_sends_claude_codes_betas_then_rigs_and_never_long_context() {
    let (request, _, _) = rewritten_request(
      "fine-grained-tool-streaming-2025-05-14,context-1m-2025-08-07,oauth-2025-04-20",
      &agent_body(),
    );

    assert_eq!(
      header(&request, "anthropic-beta"),
      Some(concat!(
        "claude-code-20250219,oauth-2025-04-20,interleaved-thinking-2025-05-14,context-management-2025-06-27,",
        "prompt-caching-scope-2026-01-05,tool-provenance-2026-10-26,thinking-token-count-2026-05-13,effort-2025-11-24,",
        "cache-diagnosis-2026-04-07,fallback-credit-2026-06-01,fine-grained-tool-streaming-2025-05-14"
      ))
    );
  }

  #[test]
  fn a_side_query_sends_the_side_query_betas_without_the_agent_ones() {
    let body = json!({ "model": "claude-haiku-5", "max_tokens": 64, "messages": [{ "role": "user", "content": "Title this" }] });

    let (request, _, _) = rewritten_request("", &body);

    assert_eq!(
      header(&request, "anthropic-beta"),
      Some(concat!(
        "oauth-2025-04-20,interleaved-thinking-2025-05-14,context-management-2025-06-27,prompt-caching-scope-2026-01-05,",
        "tool-provenance-2026-10-26,thinking-token-count-2026-05-13,claude-code-side-query-2026-09-29,",
        "structured-outputs-2025-12-15,cache-diagnosis-2026-04-07"
      ))
    );
  }

  #[test]
  fn the_system_prompt_is_led_by_the_billing_and_identity_blocks() {
    let (_, body, _) = rewritten_request("", &agent_body());

    let system = body["system"].as_array().expect("system");
    assert_eq!(system.len(), 3);
    assert!(
      system[0]["text"]
        .as_str()
        .is_some_and(|text| text.starts_with("x-anthropic-billing-header: cc_version=2.1.336.b43; cc_entrypoint=cli; cch=")),
      "{}",
      system[0]
    );
    assert_eq!(
      system[1],
      json!({ "type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude." })
    );
    assert_eq!(system[2], json!({ "type": "text", "text": "Be brief." }));
  }

  #[test]
  fn the_version_suffix_reads_the_first_human_messages_utf16_units() {
    // Expected suffixes computed with OMP's own algorithm under Bun (`anthropic.ts:466-475`).
    let suffix = |text: &str| billing(text, pinned());

    assert!(suffix("Hello there, how are you today?").contains("cc_version=2.1.336.b43;"));
    assert!(suffix("Hi \u{1F600} there, friend").contains("cc_version=2.1.336.e08;"));
    assert!(suffix("Hey").contains("cc_version=2.1.336.dd5;"));
    let image_first = json!([
      { "role": "assistant", "content": "Earlier" },
      { "role": "user", "content": [{ "type": "image", "source": {} }] },
      { "role": "user", "content": "Later" },
    ]);
    assert_eq!(first_human_text(Some(&image_first)), "");
  }

  #[test]
  fn rigs_tools_go_under_the_prefix_and_anthropics_own_keep_their_names() {
    let (_, body, _) = rewritten_request("", &agent_body());

    assert_eq!(
      [
        &body["tools"][0]["name"],
        &body["tools"][1]["name"],
        &body["tool_choice"]["name"],
        &body["messages"][1]["content"][0]["name"],
      ],
      [&json!("_lookup"), &json!("web_search"), &json!("_lookup"), &json!("_lookup")]
    );
  }

  #[test]
  fn the_fields_go_in_claude_codes_order_with_the_rest_after() {
    let (_, _, text) = rewritten_request("", &agent_body());

    let at = |field: &str| text.find(&format!("\"{field}\":")).unwrap_or_else(|| panic!("{field} is missing"));
    let order = [
      "model",
      "messages",
      "system",
      "tools",
      "max_tokens",
      "thinking",
      "stream",
      "tool_choice",
    ]
    .map(at);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
  }

  #[test]
  fn the_checksum_is_the_xxh64_of_the_body_with_its_placeholder_in_place() {
    // The expected digits computed with Bun's `xxHash64` under OMP's seed.
    let mut fixed = br#"{"model":"m","system":[{"type":"text","text":"x-anthropic-billing-header: cc_version=2.1.336.abc; cc_entrypoint=cli; cch=00000;"}]}"#.to_vec();
    attest(&mut fixed);
    let (_, body, text) = rewritten_request("", &agent_body());

    assert!(String::from_utf8(fixed).expect("text").contains("cch=66ce3;"));
    let billing = body["system"][0]["text"].as_str().expect("billing");
    let cch = billing.split("cch=").nth(1).and_then(|rest| rest.get(..5)).expect("cch");
    let placed = text.replacen(&format!("cch={cch}"), "cch=00000", 1);
    assert_eq!(format!("{:05x}", xxh64(placed.as_bytes(), CCH_SEED) & 0xf_ffff), cch);
  }

  /// A non-success reply with `body`, as a transport reports it.
  fn refused(body: &str) -> HttpError {
    HttpError::non_success_with_details(StatusCode::BAD_REQUEST, HeaderMap::new(), body.to_owned())
  }

  /// The too-old refusal requiring `version`.
  fn too_old(version: &str) -> HttpError {
    refused(&format!(
      r#"{{"type":"error","error":{{"type":"invalid_request_error","code":"claude_code_version_too_old","message":"Claude Code version {version} or newer is required"}}}}"#
    ))
  }

  /// Calls the Messages endpoint with a fresh set of versions, `answers` answering each send in turn: the user agent of every
  /// request sent, and whether the call succeeded.
  async fn sent(answers: Vec<StdResult<(), HttpError>>) -> (Vec<String>, bool) {
    let versions = Versions::new();
    let answers = Mutex::new(answers.into_iter());
    let agents = Mutex::new(Vec::new());
    let send = |request: Request<Bytes>| {
      agents
        .lock()
        .expect("agents")
        .push(header(&request, "user-agent").unwrap_or_default().to_owned());
      let answer = answers.lock().expect("answers").next().expect("an answer for each send");
      async move { answer }
    };

    let answered = call(&versions, &parts(""), agent_body().to_string().as_bytes(), send).await;

    (agents.into_inner().expect("agents"), answered.is_ok())
  }

  #[tokio::test]
  async fn a_too_old_refusal_is_sent_again_once_claiming_the_required_version() {
    let pinned = "claude-cli/2.1.336 (external, cli)".to_owned();
    let required = "claude-cli/2.1.400 (external, cli)".to_owned();

    let recovered = sent(vec![Err(too_old("2.1.400")), Ok(())]).await;
    let refused_twice = sent(vec![Err(too_old("2.1.400")), Err(too_old("2.1.400"))]).await;
    let other = sent(vec![Err(refused(
      r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
    ))])
    .await;

    assert_eq!(recovered, (vec![pinned.clone(), required.clone()], true));
    assert_eq!(refused_twice, (vec![pinned.clone(), required], false));
    assert_eq!(other, (vec![pinned], false));
  }

  #[test]
  fn only_anthropics_messages_endpoint_is_rewritten() {
    let rewritten = |uri: &str| is_messages(&uri.parse().expect("uri"));

    assert_eq!(
      [
        "https://api.anthropic.com/v1/messages",
        "https://api.anthropic.com/v1/messages?beta=true",
        "https://gateway.example.com/v1/messages",
        "https://api.anthropic.com/v1/messages/count_tokens",
        "https://api.anthropic.com/v1/oauth/token",
        "https://platform.claude.com/v1/oauth/token",
      ]
      .map(rewritten),
      [true, true, false, false, false, false]
    );
  }
}
