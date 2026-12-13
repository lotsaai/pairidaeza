//! The Codex client `version` header on ChatGPT's requests: the backend gates which models a client may call on it (OMP
//! `wire/codex.ts:24-36`), and Rig's ChatGPT dialect does not send it.

use http::{HeaderMap, HeaderValue, Uri};
use rig_core::{
  http_client::{
    Result as HttpResult,
    middleware::{Exchange, HttpMiddleware},
  },
  wasm_compat::WasmBoxedFuture,
};

/// The host of the ChatGPT backend.
const HOST: &str = "chatgpt.com";

/// The header the backend reads the client version from.
const VERSION: &str = "version";

/// The Codex client release requests claim, OMP's pin.
const CODEX_VERSION: &str = "0.172.0";

/// Adds the Codex client version to every request to the ChatGPT backend; the sign-in's own requests go without it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodexVersion;

impl CodexVersion {
  /// `headers` of a request to `uri`, with the version when it goes to the backend.
  fn versioned(uri: &Uri, headers: &mut HeaderMap) {
    if uri.host() == Some(HOST) {
      headers.insert(VERSION, HeaderValue::from_static(CODEX_VERSION));
    }
  }
}

impl HttpMiddleware for CodexVersion {
  fn before_request_headers<'a>(&'a self, exchange: Exchange<'a>, headers: &'a mut HeaderMap) -> WasmBoxedFuture<'a, HttpResult<()>> {
    Self::versioned(exchange.uri, headers);
    Box::pin(async { Ok(()) })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn requests_to_the_backend_carry_the_codex_version_and_others_do_not() {
    let versioned = |uri: &str| {
      let mut headers = HeaderMap::new();
      CodexVersion::versioned(&uri.parse().expect("uri"), &mut headers);
      headers.get(VERSION).map(|value| value.as_bytes().to_vec())
    };

    assert_eq!(
      versioned("https://chatgpt.com/backend-api/codex/responses"),
      Some(b"0.172.0".to_vec())
    );
    assert_eq!(versioned("https://auth.openai.com/oauth/token"), None);
  }
}
