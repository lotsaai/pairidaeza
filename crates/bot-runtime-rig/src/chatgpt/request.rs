use http::{HeaderMap, HeaderValue, Uri};
use rig_core::{
  http_client::{
    Result as HttpResult,
    middleware::{Exchange, HttpMiddleware},
  },
  wasm_compat::WasmBoxedFuture,
};

const HOST: &str = "chatgpt.com";

const VERSION: &str = "version";

const CODEX_VERSION: &str = "0.172.0";

#[derive(Clone, Copy, Debug)]
pub(crate) struct CodexVersion;

impl CodexVersion {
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
