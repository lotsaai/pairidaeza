//! The Claude sign-in (OMP `rules/auth/anthropic.kdl`): claude.ai's page, the code exchange at api.anthropic.com, the refresh at
//! platform.claude.com as Claude Code's axios sends it, and the one refusal that ends a grant.

use bot_runtime::PendingSignIn;
use http::{
  Method, Request, StatusCode,
  header::{ACCEPT, CONTENT_TYPE, USER_AGENT},
};
use jiff::Timestamp;
use rig_core::{
  http_client::{Bytes, DynHttpClient, Error as HttpError},
  providers::auth::{AuthContext, AuthError},
};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
  Error, Result,
  sign_in::{Authorize, Change, post},
};

/// Claude Code's public OAuth client.
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";

/// The redirect address claude.ai sends the browser to; the person pastes it, or the code the page shows, back.
const REDIRECT_URI: &str = "http://localhost:54545/callback";

/// claude.ai's sign-in page, with the login scopes; `code=true` makes the page show the code to paste.
pub(crate) const AUTHORIZE: Authorize = Authorize {
  url: "https://claude.ai/oauth/authorize",
  client_id: CLIENT_ID,
  redirect_uri: REDIRECT_URI,
  scopes: &[
    "org:create_api_key",
    "user:profile",
    "user:inference",
    "user:sessions:claude_code",
    "user:mcp_servers",
    "user:file_upload",
  ],
  extra: &[("code", "true")],
};

/// Where a code is exchanged.
const EXCHANGE_URL: &str = "https://api.anthropic.com/v1/oauth/token";

/// Where a sign-in is refreshed: Claude Code renews every login at this one address.
const REFRESH_URL: &str = "https://platform.claude.com/v1/oauth/token";

/// Claude Code's refresh scopes; `org:create_api_key` is login-only.
const REFRESH_SCOPE: &str = "user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload user:plugins";

/// The `Accept` axios sends, as Claude Code's refresh does.
const REFRESH_ACCEPT: &str = "application/json, text/plain, */*";

/// The `User-Agent` of the axios Claude Code 2.1.336 bundles.
const REFRESH_USER_AGENT: &str = "axios/1.15.2";

/// How long before its expiry an access token is renewed, in seconds, as Claude Code renews it.
const WINDOW: i64 = 5 * 60;

/// What Rig is told when a sign-in can no longer be renewed.
const ENDED: &str = "the Claude sign-in ended; sign in again";

/// A Claude sign-in as it is kept, sealed in the person's connection. The organization is fixed at sign-in; a refresh never
/// changes it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Record {
  /// The access token.
  access: String,
  /// The refresh token, when the provider gave one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  refresh: Option<String>,
  /// When the access token expires, in Unix seconds.
  expires_at: i64,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  account_id: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  email: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  organization_id: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  organization_name: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  scope: Option<String>,
}

/// The token endpoint's answer.
#[derive(Debug, Deserialize)]
struct Tokens {
  access_token: String,
  refresh_token: Option<String>,
  expires_in: i64,
  account: Option<Account>,
  organization: Option<Organization>,
  scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Account {
  uuid: Option<String>,
  email_address: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Organization {
  uuid: Option<String>,
  name: Option<String>,
}

impl Record {
  /// The sign-in `tokens` answered at `now`.
  fn signed_in(tokens: Tokens, now: i64) -> Self {
    let (account_id, email) = tokens.account.map_or((None, None), |account| (account.uuid, account.email_address));
    let (organization_id, organization_name) = tokens
      .organization
      .map_or((None, None), |organization| (organization.uuid, organization.name));
    Self {
      access: tokens.access_token,
      refresh: tokens.refresh_token,
      expires_at: now.saturating_add(tokens.expires_in),
      account_id,
      email,
      organization_id,
      organization_name,
      scope: tokens.scope,
    }
  }

  /// This sign-in renewed by `tokens` at `now`: a refresh token the answer leaves out keeps the previous one, and the account and
  /// email it leaves out stay; the organization and scopes are the sign-in's.
  fn refreshed(self, tokens: Tokens, now: i64) -> Self {
    let (account_id, email) = tokens.account.map_or((None, None), |account| (account.uuid, account.email_address));
    Self {
      access: tokens.access_token,
      refresh: tokens.refresh_token.or(self.refresh),
      expires_at: now.saturating_add(tokens.expires_in),
      account_id: account_id.or(self.account_id),
      email: email.or(self.email),
      ..self
    }
  }

  /// The credential a request is sent with.
  fn context(&self) -> AuthContext {
    AuthContext {
      api_key: self.access.clone().into(),
      account_id: None,
      api_base: None,
    }
  }
}

/// The code exchange's body, in OMP's order (`registry/engine/oauth-code.ts:226-239`).
#[derive(Serialize)]
struct Exchange<'a> {
  grant_type: &'static str,
  client_id: &'static str,
  code: &'a str,
  redirect_uri: &'a str,
  code_verifier: &'a str,
  state: &'a str,
}

/// The refresh's body (`registry/engine/refresh.ts:90-104`).
#[derive(Serialize)]
struct Renewal<'a> {
  grant_type: &'static str,
  refresh_token: &'a str,
  client_id: &'static str,
  #[serde(skip_serializing_if = "Option::is_none")]
  scope: Option<&'static str>,
}

/// The current time in Unix seconds.
fn now() -> i64 {
  Timestamp::now().as_second()
}

/// A JSON `POST` of `body` to `url`, with `headers`.
fn json_request(url: &str, headers: &[(&str, &str)], body: &impl Serialize) -> Result<Request<Bytes>, AuthError> {
  let body = serde_json::to_vec(body)?;
  let mut request = Request::builder().method(Method::POST).uri(url);
  for (name, value) in headers {
    request = request.header(*name, *value);
  }
  Ok(
    request
      .header(CONTENT_TYPE, "application/json")
      .body(Bytes::from(body))
      .map_err(HttpError::Protocol)?,
  )
}

/// The exchange of `code`, which came back with `state`, for the browser sign-in `pending`.
fn exchange_request(pending: &PendingSignIn, code: &str, state: &str) -> Result<Request<Bytes>, AuthError> {
  let body = Exchange {
    grant_type: "authorization_code",
    client_id: CLIENT_ID,
    code,
    redirect_uri: &pending.redirect_uri,
    code_verifier: pending.verifier.expose_secret(),
    state,
  };
  json_request(EXCHANGE_URL, &[], &body)
}

/// The refresh of `refresh`, asking for `scope` when given.
fn refresh_request(refresh: &str, scope: Option<&'static str>) -> Result<Request<Bytes>, AuthError> {
  let body = Renewal {
    grant_type: "refresh_token",
    refresh_token: refresh,
    client_id: CLIENT_ID,
    scope,
  };
  let headers = [(ACCEPT.as_str(), REFRESH_ACCEPT), (USER_AGENT.as_str(), REFRESH_USER_AGENT)];
  json_request(REFRESH_URL, &headers, &body)
}

/// Exchanges `code`, which came back with `state`, for the browser sign-in `pending`: answers the sign-in's record.
///
/// # Errors
/// Returns a sign-in error when the provider refused the exchange or its answer does not read.
pub(crate) async fn exchange(http: &DynHttpClient, pending: &PendingSignIn, code: &str, state: &str) -> Result<SecretString> {
  let signed_in = async {
    let tokens: Tokens = serde_json::from_slice(&post(http, exchange_request(pending, code, state)?).await?)?;
    Ok::<_, AuthError>(serde_json::to_string(&Record::signed_in(tokens, now()))?)
  };
  signed_in
    .await
    .map(SecretString::from)
    .map_err(|error| Error::SignIn(Box::new(error)))
}

/// What a token endpoint's refusal says (RFC 6749 §5.2): its `error`, which some servers nest as `error.type`, and its
/// `error_description`.
fn refusal(body: &str) -> (Option<String>, Option<String>) {
  let Ok(Value::Object(body)) = serde_json::from_str::<Value>(body) else {
    return (None, None);
  };
  let code = match body.get("error") {
    Some(Value::String(code)) => Some(code.clone()),
    Some(Value::Object(error)) => error.get("type").and_then(Value::as_str).map(str::to_owned),
    _ => None,
  };
  let description = body.get("error_description").and_then(Value::as_str).map(str::to_owned);
  (code, description)
}

/// The refusal of a failed token request, with its status, when the endpoint answered.
fn refused(error: &AuthError) -> Option<(StatusCode, Option<String>, Option<String>)> {
  let AuthError::Http(error) = error else {
    return None;
  };
  let (code, description) = refusal(error.non_success_body()?);
  Some((error.non_success_status()?, code, description))
}

/// Whether a failed refresh proves the grant dead: only a 400 or 401 naming `invalid_grant`, unless it says the account is on hold,
/// which its owner can appeal (OMP `registry/engine/common.ts:236-243`, `anthropic.kdl:58`). Any other failure keeps the sign-in.
fn is_dead(error: &AuthError) -> bool {
  refused(error).is_some_and(|(status, code, description)| {
    matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED)
      && code.as_deref() == Some("invalid_grant")
      && description.as_deref() != Some("account_on_hold")
  })
}

/// Renews `refresh` at the refresh endpoint: with Claude Code's scopes, then once more without any when a grant from before one
/// of them refuses them (`registry/engine/refresh.ts:105-115`).
async fn renew(http: &DynHttpClient, refresh: &str) -> Result<Tokens, AuthError> {
  let answer = match post(http, refresh_request(refresh, Some(REFRESH_SCOPE))?).await {
    Err(error) => {
      let error = AuthError::Http(error);
      let scope_refused =
        refused(&error).is_some_and(|(status, code, _)| status == StatusCode::BAD_REQUEST && code.as_deref() == Some("invalid_scope"));
      if !scope_refused {
        return Err(error);
      }
      post(http, refresh_request(refresh, None)?).await?
    }
    Ok(answer) => answer,
  };
  Ok(serde_json::from_slice(&answer)?)
}

/// The credential of the Claude sign-in `record`, renewed through `http` within five minutes of its expiry, and what that did to
/// the record. A sign-in without a refresh token, or whose grant the provider ended, is lost once it must be renewed; a refresh that
/// fails otherwise keeps the sign-in, and its access token while it lasts.
pub(crate) async fn refresh(record: &str, http: &DynHttpClient) -> (Result<AuthContext, AuthError>, Change) {
  let record: Record = match serde_json::from_str(record) {
    Ok(record) => record,
    Err(error) => return (Err(AuthError::Json(error)), Change::Unchanged),
  };
  let now = now();
  if now < record.expires_at.saturating_sub(WINDOW) {
    return (Ok(record.context()), Change::Unchanged);
  }
  let lasting = now < record.expires_at;
  let Some(refresh) = record.refresh.clone() else {
    return if lasting {
      (Ok(record.context()), Change::Unchanged)
    } else {
      (Err(AuthError::Message(ENDED.to_owned())), Change::Lost)
    };
  };
  match renew(http, &refresh).await {
    Ok(tokens) => {
      let refreshed = record.refreshed(tokens, now);
      match serde_json::to_string(&refreshed) {
        Ok(kept) => (Ok(refreshed.context()), Change::Refreshed(kept)),
        Err(error) => (Err(AuthError::Json(error)), Change::Unchanged),
      }
    }
    Err(error) if is_dead(&error) => {
      report(
        &error,
        "the provider ended a Claude sign-in's grant; the connection must be signed in again",
      );
      (Err(AuthError::Message(ENDED.to_owned())), Change::Lost)
    }
    Err(error) if lasting => {
      report(
        &error,
        "refreshing a Claude sign-in failed; its access token is used until it expires",
      );
      (Ok(record.context()), Change::Unchanged)
    }
    Err(error) => (Err(error), Change::Unchanged),
  }
}

/// Logs why a refresh failed: the refusal's status and OAuth error code, which carry no token, or that no reply came.
fn report(error: &AuthError, what: &'static str) {
  match refused(error) {
    Some((status, code, _)) => tracing::warn!(status = status.as_u16(), error = code.as_deref().unwrap_or("none"), "{what}"),
    None => tracing::warn!(error = "no reply", "{what}"),
  }
}

#[cfg(test)]
mod tests {
  use std::io;

  use http::HeaderMap;
  use protocol::SignInProvider;
  use serde_json::json;

  use super::*;
  use crate::sign_in::http;

  fn body(request: &Request<Bytes>) -> Value {
    serde_json::from_slice(request.body()).expect("a JSON body")
  }

  fn header<'a>(request: &'a Request<Bytes>, name: &str) -> Option<&'a str> {
    request.headers().get(name).and_then(|value| value.to_str().ok())
  }

  #[test]
  fn the_code_is_exchanged_as_json_with_the_verifier_redirect_and_state() {
    let pending = PendingSignIn {
      provider: SignInProvider::Claude,
      state: "the-state".into(),
      verifier: SecretString::from("the-verifier"),
      redirect_uri: REDIRECT_URI.into(),
    };

    let request = exchange_request(&pending, "the-code", "the-state").expect("request");

    assert_eq!(
      (request.method(), request.uri().to_string().as_str()),
      (&Method::POST, EXCHANGE_URL)
    );
    assert_eq!(header(&request, "content-type"), Some("application/json"));
    assert_eq!(
      body(&request),
      json!({
        "grant_type": "authorization_code",
        "client_id": CLIENT_ID,
        "code": "the-code",
        "redirect_uri": "http://localhost:54545/callback",
        "code_verifier": "the-verifier",
        "state": "the-state",
      })
    );
  }

  #[test]
  fn a_refresh_goes_to_platform_claude_com_as_axios_sends_it_and_can_leave_its_scopes_out() {
    let scoped = refresh_request("the-refresh", Some(REFRESH_SCOPE)).expect("request");
    let bare = refresh_request("the-refresh", None).expect("request");

    assert_eq!(scoped.uri().to_string(), "https://platform.claude.com/v1/oauth/token");
    assert_eq!(
      [
        header(&scoped, "accept"),
        header(&scoped, "user-agent"),
        header(&scoped, "content-type")
      ],
      [
        Some("application/json, text/plain, */*"),
        Some("axios/1.15.2"),
        Some("application/json")
      ]
    );
    assert_eq!(
      body(&scoped),
      json!({
        "grant_type": "refresh_token",
        "refresh_token": "the-refresh",
        "client_id": CLIENT_ID,
        "scope": "user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload user:plugins",
      })
    );
    assert_eq!(body(&bare).get("scope"), None);
  }

  /// A refusal from the token endpoint with `status` and `body`.
  fn refusal_of(status: StatusCode, body: &Value) -> AuthError {
    AuthError::Http(HttpError::non_success_with_details(status, HeaderMap::new(), body.to_string()))
  }

  #[test]
  fn only_an_invalid_grant_on_400_or_401_not_on_hold_ends_the_sign_in() {
    let grant = json!({ "error": "invalid_grant", "error_description": "Refresh token revoked" });
    let dead = [
      refusal_of(StatusCode::BAD_REQUEST, &grant),
      refusal_of(StatusCode::UNAUTHORIZED, &grant),
      refusal_of(StatusCode::BAD_REQUEST, &json!({ "error": { "type": "invalid_grant" } })),
    ];
    let kept = [
      refusal_of(StatusCode::FORBIDDEN, &grant),
      refusal_of(StatusCode::INTERNAL_SERVER_ERROR, &grant),
      refusal_of(StatusCode::TOO_MANY_REQUESTS, &json!({ "error": "rate_limit_error" })),
      refusal_of(StatusCode::BAD_REQUEST, &json!({ "error": "invalid_scope" })),
      refusal_of(
        StatusCode::BAD_REQUEST,
        &json!({ "error": "invalid_grant", "error_description": "account_on_hold" }),
      ),
      AuthError::Http(HttpError::transient(io::Error::other("reset"))),
    ];

    assert!(dead.iter().all(is_dead));
    assert!(!kept.iter().any(is_dead));
  }

  #[test]
  fn a_sign_in_keeps_what_the_token_answer_says_and_a_refresh_keeps_the_organization_and_an_unrotated_token() {
    let tokens = |value: Value| serde_json::from_value::<Tokens>(value).expect("tokens");
    let signed_in = Record::signed_in(
      tokens(json!({
        "access_token": "access-1", "refresh_token": "refresh-1", "expires_in": 3600, "scope": "user:inference",
        "account": { "uuid": "account-1", "email_address": "ada@example.com" },
        "organization": { "uuid": "organization-1", "name": "Ada's" },
      })),
      1000,
    );

    let refreshed = signed_in.clone().refreshed(
      tokens(json!({ "access_token": "access-2", "expires_in": 60, "organization": { "uuid": "other", "name": "Other" } })),
      5000,
    );

    assert_eq!(
      signed_in,
      Record {
        access: "access-1".into(),
        refresh: Some("refresh-1".into()),
        expires_at: 4600,
        account_id: Some("account-1".into()),
        email: Some("ada@example.com".into()),
        organization_id: Some("organization-1".into()),
        organization_name: Some("Ada's".into()),
        scope: Some("user:inference".into()),
      }
    );
    assert_eq!(
      refreshed,
      Record {
        access: "access-2".into(),
        expires_at: 5060,
        ..signed_in
      }
    );
  }

  /// A record of `access` with `refresh`, expiring `in_seconds` from now.
  fn record(refresh: Option<&str>, in_seconds: i64) -> String {
    json!({ "access": "access-1", "refresh": refresh, "expires_at": now() + in_seconds }).to_string()
  }

  #[tokio::test]
  async fn a_token_more_than_five_minutes_from_expiry_is_used_as_it_is() {
    let (answer, change) = refresh(&record(Some("refresh-1"), 3600), &http().expect("http")).await;

    assert_eq!(
      (answer.expect("a credential").api_key.expose(), change),
      ("access-1", Change::Unchanged)
    );
  }

  #[tokio::test]
  async fn an_expired_sign_in_without_a_refresh_token_is_lost() {
    let (answer, change) = refresh(&record(None, -1), &http().expect("http")).await;

    assert!(matches!(answer, Err(AuthError::Message(_))), "{answer:?}");
    assert_eq!(change, Change::Lost);
  }
}
