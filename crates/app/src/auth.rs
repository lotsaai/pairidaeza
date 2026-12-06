use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

/// Where the native session's tokens are kept on the device.
const TOKEN_KEY: &str = "pairidaeza.tokens";

/// Provider tokens from a sign-in or a refresh.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tokens {
  /// Bearer token for the API.
  pub access_token: String,
  /// Exchanged for new tokens when the access token expires.
  pub refresh_token: Option<String>,
  /// When the access token expires, in seconds since the Unix epoch.
  pub expires_at: Option<u64>,
}

/// A started sign-in: the provider page to open, and the transaction `finish` checks the callback against.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SignInStart {
  /// The provider's authorization page.
  pub url: String,
  /// The private state of this sign-in, passed back to `finish`.
  pub transaction: String,
}

/// Native OpenID Connect authorization operations.
#[module]
pub struct NativeAuth;

#[module]
impl NativeAuth {
  /// Starts a PKCE authorization transaction: the provider page to open and the transaction's private state.
  pub async fn begin() -> Result<SignInStart, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
      background(native::begin()).await.map_err(|e| e.to_string())?
    }
    #[cfg(target_arch = "wasm32")]
    {
      Err("Native authentication is unavailable on web".into())
    }
  }

  /// Validates a callback and exchanges its code for provider tokens.
  pub async fn finish(transaction: String, callback: String) -> Result<Tokens, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
      background(native::finish(transaction, callback)).await.map_err(|e| e.to_string())?
    }
    #[cfg(target_arch = "wasm32")]
    {
      let _ = (transaction, callback);
      Err("Native authentication is unavailable on web".into())
    }
  }

  /// Exchanges a refresh token for new provider tokens.
  pub async fn refresh(refresh_token: String) -> Result<Tokens, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
      background(native::refresh(refresh_token)).await.map_err(|e| e.to_string())?
    }
    #[cfg(target_arch = "wasm32")]
    {
      let _ = refresh_token;
      Err("Native authentication is unavailable on web".into())
    }
  }

  /// The tokens kept on the device, if any; kept tokens that are not valid tokens count as none.
  pub async fn stored() -> Option<Tokens> {
    Storage::get_item(TOKEN_KEY).and_then(|text| serde_json::from_str(&text).ok())
  }

  /// Keeps `tokens` on the device.
  pub async fn store(tokens: Tokens) -> Result<(), String> {
    let text = serde_json::to_string(&tokens).map_err(|e| e.to_string())?;
    Storage::set_item(TOKEN_KEY, text).map_err(|e| e.to_string())
  }

  /// Removes the tokens kept on the device.
  pub async fn forget() -> Result<(), String> {
    Storage::remove_item(TOKEN_KEY);
    Ok(())
  }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
  use std::time::{SystemTime, UNIX_EPOCH};

  use openidconnect::{
    AuthenticationFlow, AuthorizationCode, ClientId, CsrfToken, IssuerUrl, Nonce, OAuth2TokenResponse, PkceCodeChallenge, PkceCodeVerifier,
    RedirectUrl, RefreshToken, Scope,
    core::{CoreClient, CoreProviderMetadata, CoreResponseType, CoreTokenResponse, CoreUserInfoClaims},
  };
  use serde::{Deserialize, Serialize};

  use super::{SignInStart, Tokens};

  const ISSUER: &str = "https://auth.lotsa.ai";
  const CLIENT: &str = env!("PAIRIDAEZA_AUTH__NATIVE_CLIENT_ID");
  const REDIRECT: &str = "ai.lotsa.pairidaeza:/auth";
  const AUDIENCE: &str = "urn:zitadel:iam:org:project:id:399106433292993198:aud";

  #[derive(Serialize, Deserialize)]
  struct Transaction {
    state: String,
    nonce: String,
    verifier: String,
  }

  fn http_client() -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
    #[cfg(target_os = "android")]
    let builder = {
      let certificates = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|certificate| reqwest::Certificate::from_der(certificate.as_ref()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
      builder.tls_certs_only(certificates)
    };
    builder.build().map_err(|e| e.to_string())
  }

  async fn request(client: reqwest::Client, request: http::Request<Vec<u8>>) -> Result<http::Response<Vec<u8>>, reqwest::Error> {
    let response = client.execute(request.try_into()?).await?;
    let status = response.status();
    let headers = response.headers().clone();
    let mut result = http::Response::new(response.bytes().await?.to_vec());
    *result.status_mut() = status;
    *result.headers_mut() = headers;
    Ok(result)
  }

  /// The tokens of `response`; a provider that rotates no refresh token keeps `old_refresh`.
  fn tokens_from(response: &CoreTokenResponse, old_refresh: Option<String>) -> Tokens {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    Tokens {
      access_token: response.access_token().secret().clone(),
      refresh_token: response.refresh_token().map(|t| t.secret().clone()).or(old_refresh),
      expires_at: response.expires_in().map(|d| now.saturating_add(d.as_secs())),
    }
  }

  pub async fn begin() -> Result<SignInStart, String> {
    let http = http_client()?;
    let send = |r| request(http.clone(), r);
    let metadata = CoreProviderMetadata::discover_async(IssuerUrl::new(ISSUER.into()).map_err(|e| e.to_string())?, &send)
      .await
      .map_err(|e| e.to_string())?;
    let client = CoreClient::from_provider_metadata(metadata, ClientId::new(CLIENT.into()), None)
      .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).map_err(|e| e.to_string())?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state, nonce) = client
      .authorize_url(
        AuthenticationFlow::<CoreResponseType>::AuthorizationCode,
        CsrfToken::new_random,
        Nonce::new_random,
      )
      .add_scope(Scope::new("profile".into()))
      .add_scope(Scope::new("email".into()))
      .add_scope(Scope::new("offline_access".into()))
      .add_scope(Scope::new(AUDIENCE.into()))
      .set_pkce_challenge(challenge)
      .url();
    let transaction = Transaction {
      state: state.secret().clone(),
      nonce: nonce.secret().clone(),
      verifier: verifier.secret().clone(),
    };
    Ok(SignInStart {
      url: url.as_str().to_owned(),
      transaction: serde_json::to_string(&transaction).map_err(|e| e.to_string())?,
    })
  }

  pub async fn finish(transaction: String, callback: String) -> Result<Tokens, String> {
    let transaction: Transaction = serde_json::from_str(&transaction).map_err(|e| e.to_string())?;
    let url = url::Url::parse(&callback).map_err(|e| e.to_string())?;
    if url.scheme() != "ai.lotsa.pairidaeza" || url.host_str().is_some() || url.path() != "/auth" || url.fragment().is_some() {
      return Err("Invalid callback".into());
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (key, value) in url.query_pairs() {
      let slot = match key.as_ref() {
        "code" => &mut code,
        "state" => &mut state,
        "error" => &mut error,
        _ => continue,
      };
      if slot.replace(value.into_owned()).is_some() {
        return Err("Duplicate callback parameter".into());
      }
    }
    if state.as_deref() != Some(transaction.state.as_str()) {
      return Err("Invalid authorization state".into());
    }
    if error.is_some() {
      return Err("Sign-in was not completed".into());
    }
    let code = code.filter(|s| !s.is_empty()).ok_or("Missing authorization code")?;
    let http = http_client()?;
    let send = |r| request(http.clone(), r);
    let metadata = CoreProviderMetadata::discover_async(IssuerUrl::new(ISSUER.into()).map_err(|e| e.to_string())?, &send)
      .await
      .map_err(|e| e.to_string())?;
    let client = CoreClient::from_provider_metadata(metadata, ClientId::new(CLIENT.into()), None)
      .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).map_err(|e| e.to_string())?);
    let response = client
      .exchange_code(AuthorizationCode::new(code))
      .map_err(|e| e.to_string())?
      .set_pkce_verifier(PkceCodeVerifier::new(transaction.verifier))
      .request_async(&send)
      .await
      .map_err(|e| e.to_string())?;
    let verifier = client.id_token_verifier().set_other_audience_verifier_fn(trusted_audience);
    let nonce = Nonce::new(transaction.nonce);
    let claims = response
      .extra_fields()
      .id_token()
      .ok_or("Missing ID token")?
      .claims(&verifier, &nonce)
      .map_err(|e| e.to_string())?;
    let _: CoreUserInfoClaims = client
      .user_info(response.access_token().clone(), Some(claims.subject().clone()))
      .map_err(|e| e.to_string())?
      .request_async(&send)
      .await
      .map_err(|e| e.to_string())?;
    Ok(tokens_from(&response, None))
  }

  fn trusted_audience(audience: &openidconnect::Audience) -> bool {
    audience.as_str() == env!("PAIRIDAEZA_AUTH__PROJECT_ID") || audience.as_str() == env!("PAIRIDAEZA_AUTH__CLIENT_ID")
  }

  pub async fn refresh(refresh_token: String) -> Result<Tokens, String> {
    let http = http_client()?;
    let send = |r| request(http.clone(), r);
    let metadata = CoreProviderMetadata::discover_async(IssuerUrl::new(ISSUER.into()).map_err(|e| e.to_string())?, &send)
      .await
      .map_err(|e| e.to_string())?;
    let client = CoreClient::from_provider_metadata(metadata, ClientId::new(CLIENT.into()), None);
    let response = client
      .exchange_refresh_token(&RefreshToken::new(refresh_token.clone()))
      .map_err(|e| e.to_string())?
      .request_async(&send)
      .await
      .map_err(|e| e.to_string())?;
    Ok(tokens_from(&response, Some(refresh_token)))
  }

  #[cfg(test)]
  mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn only_configured_additional_audiences_are_trusted() {
      for audience in [env!("PAIRIDAEZA_AUTH__PROJECT_ID"), env!("PAIRIDAEZA_AUTH__CLIENT_ID")] {
        assert!(trusted_audience(&openidconnect::Audience::new(audience.into())));
      }
      for audience in ["", "untrusted-client", "399106433292993198-extra"] {
        assert!(!trusted_audience(&openidconnect::Audience::new(audience.into())));
      }
    }

    #[test]
    fn tokens_keep_optional_and_rotated_refresh_tokens() {
      let response: CoreTokenResponse = serde_json::from_str(r#"{"access_token": "access", "token_type": "Bearer"}"#).unwrap();
      let tokens = tokens_from(&response, None);
      assert_eq!(tokens.access_token, "access");
      assert_eq!(tokens.refresh_token, None);
      assert_eq!(tokens_from(&response, Some("old".into())).refresh_token.as_deref(), Some("old"));

      let rotated: CoreTokenResponse =
        serde_json::from_str(r#"{"access_token": "access", "token_type": "Bearer", "refresh_token": "new"}"#).unwrap();
      assert_eq!(tokens_from(&rotated, Some("old".into())).refresh_token.as_deref(), Some("new"));
    }

    #[tokio::test]
    #[ignore = "requires the real identity provider"]
    async fn provider_authorization_request_binds_pkce_state_and_nonce() {
      let started = begin().await.unwrap();
      let transaction: Transaction = serde_json::from_str(&started.transaction).unwrap();
      let url = url::Url::parse(&started.url).unwrap();
      let params: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
      let verifier = PkceCodeVerifier::new(transaction.verifier);
      let challenge = PkceCodeChallenge::from_code_verifier_sha256(&verifier);
      assert_eq!(params.get("state").map(String::as_str), Some(transaction.state.as_str()));
      assert_eq!(params.get("nonce").map(String::as_str), Some(transaction.nonce.as_str()));
      assert_eq!(params.get("code_challenge").map(String::as_str), Some(challenge.as_str()));
      assert_eq!(params.get("code_challenge_method").map(String::as_str), Some("S256"));
    }

    /// What ChromeDriver answers a performance log read with (`/se/log`).
    #[derive(serde::Deserialize)]
    struct PerformanceLog {
      value: Vec<PerformanceEntry>,
    }

    /// One performance log entry: a DevTools event, encoded.
    #[derive(serde::Deserialize)]
    struct PerformanceEntry {
      message: String,
    }

    /// A DevTools event, as a performance log entry's message holds it.
    #[derive(serde::Deserialize)]
    struct DevtoolsEvent {
      message: DevtoolsMessage,
    }

    /// The event's method and the parameters a native redirect can show in.
    #[derive(serde::Deserialize)]
    struct DevtoolsMessage {
      #[serde(default)]
      method: String,
      params: DevtoolsParams,
    }

    /// The parameters of the events a redirect or navigation shows in.
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct DevtoolsParams {
      #[serde(default)]
      headers: HashMap<String, String>,
      response: Option<DevtoolsResponse>,
      redirect_response: Option<DevtoolsResponse>,
      request: Option<DevtoolsRequest>,
      url: Option<String>,
    }

    /// A response's headers.
    #[derive(serde::Deserialize)]
    struct DevtoolsResponse {
      #[serde(default)]
      headers: HashMap<String, String>,
    }

    /// A request's URL.
    #[derive(serde::Deserialize)]
    struct DevtoolsRequest {
      url: String,
    }

    fn callback_from_event(event: &DevtoolsEvent) -> Option<&str> {
      let params = &event.message.params;
      let headers = [
        Some(&params.headers),
        params.response.as_ref().map(|r| &r.headers),
        params.redirect_response.as_ref().map(|r| &r.headers),
      ];
      let locations = headers.into_iter().flatten().filter_map(|headers| {
        headers
          .iter()
          .find_map(|(key, value)| key.eq_ignore_ascii_case("location").then_some(value.as_str()))
      });
      let navigation = match event.message.method.as_str() {
        "Network.requestWillBeSent" => params.request.as_ref().map(|request| request.url.as_str()),
        "Page.frameRequestedNavigation" | "Page.frameScheduledNavigation" => params.url.as_deref(),
        _ => None,
      };
      locations
        .chain(navigation)
        .find(|value| url::Url::parse(value).is_ok_and(|url| url.scheme() == "ai.lotsa.pairidaeza"))
    }

    #[test]
    fn captures_native_redirect_from_chrome_events() {
      let callback = "ai.lotsa.pairidaeza:/auth?code=example&state=example";
      for event in [
        format!(
          r#"{{"message": {{"method": "Network.responseReceivedExtraInfo", "params": {{"headers": {{"location": "{callback}"}}}}}}}}"#
        ),
        format!(
          r#"{{"message": {{"method": "Network.requestWillBeSent", "params": {{"redirectResponse": {{"headers": {{"Location": "{callback}"}}}}}}}}}}"#
        ),
        format!(r#"{{"message": {{"method": "Network.requestWillBeSent", "params": {{"request": {{"url": "{callback}"}}}}}}}}"#),
        format!(r#"{{"message": {{"method": "Page.frameRequestedNavigation", "params": {{"url": "{callback}"}}}}}}"#),
      ] {
        let event: DevtoolsEvent = serde_json::from_str(&event).unwrap();
        assert_eq!(callback_from_event(&event), Some(callback));
      }
      let other: DevtoolsEvent =
        serde_json::from_str(r#"{"message": {"params": {"headers": {"Location": "https://example.com/"}}}}"#).unwrap();
      assert!(callback_from_event(&other).is_none());
    }

    #[tokio::test]
    #[ignore = "requires the real identity provider and managed browser"]
    async fn real_provider_native_finish_and_bootstrap() {
      use std::{fs, path::Path, time::Duration};

      use eyre::{WrapErr, eyre};
      use fantoccini::{Client, ClientBuilder, Locator};
      use reqwest::StatusCode;
      use serde::Serialize;

      use crate::bootstrap::Bootstrap;

      /// A ChromeDriver log read.
      #[derive(Serialize)]
      struct LogRequest {
        r#type: &'static str,
      }

      /// The Chrome binary and its arguments (`goog:chromeOptions`).
      #[derive(Serialize)]
      struct ChromeOptions {
        binary: String,
        args: [&'static str; 1],
      }

      /// Which browser logs to keep (`goog:loggingPrefs`).
      #[derive(Serialize)]
      struct LoggingPrefs {
        performance: &'static str,
      }

      async fn journey(client: &Client, user: &str, email: &str, password: &str) -> eyre::Result<Tokens> {
        let started = begin().await.map_err(|error| eyre!(error)).wrap_err("start native authorization")?;
        client.goto(&started.url).await.wrap_err("open authorization")?;
        client
          .wait()
          .for_element(Locator::Css("input[name='loginName']"))
          .await
          .wrap_err("find provider username")?
          .send_keys(user)
          .await
          .wrap_err("enter provider username")?;
        client
          .find(Locator::Css("button[type='submit']"))
          .await
          .wrap_err("find username submit")?
          .click()
          .await
          .wrap_err("submit username")?;
        client
          .wait()
          .for_element(Locator::Css("input[type='password']"))
          .await
          .wrap_err("find provider password")?
          .send_keys(password)
          .await
          .wrap_err("enter provider password")?;
        client
          .find(Locator::Css("button[type='submit']"))
          .await
          .wrap_err("find password submit")?
          .click()
          .await
          .wrap_err("submit password")?;

        let session = client
          .session_id()
          .await
          .wrap_err("read browser session")?
          .ok_or_else(|| eyre!("missing browser session"))?;
        let http = reqwest::Client::new();
        let log_url = format!("http://127.0.0.1:17812/session/{session}/se/log");
        let mut callback = None;
        for _ in 0..60 {
          let log: PerformanceLog = http
            .post(&log_url)
            .json(&LogRequest { r#type: "performance" })
            .send()
            .await
            .wrap_err("read browser network events")?
            .error_for_status()
            .wrap_err("browser network events rejected")?
            .json()
            .await
            .wrap_err("decode browser network events")?;
          for entry in log.value {
            // The log holds every DevTools event; only those with a redirect's or navigation's shape can carry the callback.
            let Ok(event) = serde_json::from_str::<DevtoolsEvent>(&entry.message) else {
              continue;
            };
            callback = callback_from_event(&event).map(str::to_owned);
            if callback.is_some() {
              break;
            }
          }
          if callback.is_some() {
            break;
          }
          tokio::time::sleep(Duration::from_millis(250)).await;
        }
        let callback = callback.ok_or_else(|| eyre!("provider did not redirect to native callback"))?;
        let tokens = finish(started.transaction, callback)
          .await
          .map_err(|error| eyre!(error))
          .wrap_err("finish native authorization")?;
        if tokens.access_token.is_empty() {
          return Err(eyre!("missing access token"));
        }
        let access = tokens.access_token.clone();
        // The run's API (.mise/lib/test-api.sh): this workspace load is the user's first, so it records them before the seed.
        let workspace = format!(
          "{}/api/v1/data/bootstrap",
          std::env::var("PAIRIDAEZA_API_URL").expect("PAIRIDAEZA_API_URL must be set")
        );
        let bootstrap: Bootstrap = http
          .get(workspace.as_str())
          .bearer_auth(access)
          .send()
          .await
          .wrap_err("request native bootstrap")?
          .error_for_status()
          .wrap_err("native bootstrap rejected")?
          .json()
          .await
          .wrap_err("decode native bootstrap")?;
        if bootstrap.user.email != email {
          return Err(eyre!("native bootstrap is not the signed-in user's"));
        }
        // The provider replaces the access token on refresh: the API must refuse the old one with 401, so a client refreshes or signs in.
        let refresh_token = tokens
          .refresh_token
          .clone()
          .ok_or_else(|| eyre!("the provider must issue a refresh token"))?;
        let refreshed = refresh(refresh_token)
          .await
          .map_err(|error| eyre!(error))
          .wrap_err("refresh native tokens")?;
        let replaced = http
          .get(workspace.as_str())
          .bearer_auth(&tokens.access_token)
          .send()
          .await
          .wrap_err("request bootstrap with the replaced token")?
          .status();
        if replaced != StatusCode::UNAUTHORIZED {
          return Err(eyre!("a replaced access token must answer 401, got {replaced}"));
        }
        Ok(refreshed)
      }

      let user = std::env::var("TEST_USER").expect("TEST_USER must be set");
      let email = std::env::var("TEST_USER_EMAIL").expect("TEST_USER_EMAIL must be set");
      let password = std::env::var("TEST_PASSWORD").expect("TEST_PASSWORD must be set");
      let chrome = std::env::var("PAIRIDAEZA_TEST_CHROME").expect("PAIRIDAEZA_TEST_CHROME must be set");
      rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("install rustls crypto provider");
      let mut caps = serde_json::Map::new();
      let chrome_options = ChromeOptions {
        binary: chrome,
        args: ["--headless=new"],
      };
      caps.insert(
        "goog:chromeOptions".into(),
        serde_json::to_value(chrome_options).expect("encode Chrome options"),
      );
      caps.insert(
        "goog:loggingPrefs".into(),
        serde_json::to_value(LoggingPrefs { performance: "ALL" }).expect("encode logging preferences"),
      );
      let client = ClientBuilder::rustls()
        .expect("WebDriver TLS setup failed")
        .capabilities(caps)
        .connect("http://127.0.0.1:17812")
        .await
        .expect("WebDriver session could not start");
      let result = journey(&client, &user, &email, &password).await;
      let closed = client.close().await;
      let tokens = result.expect("native provider authentication journey failed");
      closed.expect("WebDriver session could not close");
      // The UI test runs start the app signed in with these tokens, and the refresh test with them expired (app/testing/test-app.ts);
      // the journey's workspace load against the run's API is the user's first, which records them before the seed (.mise/lib/test-api.sh).
      let session = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-session");
      fs::create_dir_all(&session).expect("create the test session directory");
      let expired = Tokens {
        access_token: "expired".into(),
        expires_at: Some(0),
        ..tokens.clone()
      };
      fs::write(session.join("tokens.json"), serde_json::to_string(&tokens).expect("encode tokens"))
        .expect("write the test session tokens");
      fs::write(
        session.join("expired.json"),
        serde_json::to_string(&expired).expect("encode tokens"),
      )
      .expect("write the expired test session tokens");
      fs::write(session.join("access-token"), &tokens.access_token).expect("write the test session access token");
    }

    #[tokio::test]
    async fn callback_rejects_invalid_redirects_and_parameters_before_network() {
      let tx = serde_json::to_string(&Transaction {
        state: "expected".into(),
        nonce: "nonce".into(),
        verifier: "verifier".into(),
      })
      .unwrap();
      for callback in [
        "https://auth.lotsa.ai/auth?code=x&state=expected",
        "ai.lotsa.pairidaeza://host/auth?code=x&state=expected",
        "ai.lotsa.pairidaeza:/auth?code=x&state=expected#fragment",
        "ai.lotsa.pairidaeza:/auth?code=x",
        "ai.lotsa.pairidaeza:/auth?code=x&state=wrong",
        "ai.lotsa.pairidaeza:/auth?code=x&state=expected&state=expected",
        "ai.lotsa.pairidaeza:/auth?code=x&code=y&state=expected",
        "ai.lotsa.pairidaeza:/auth?error=a&error=b&state=expected",
        "ai.lotsa.pairidaeza:/auth?code=&state=expected",
        "ai.lotsa.pairidaeza:/auth?error=access_denied&state=expected",
        "ai.lotsa.pairidaeza:/other?code=x&state=expected",
      ] {
        finish(tx.clone(), callback.into()).await.unwrap_err();
      }
    }
  }
}
