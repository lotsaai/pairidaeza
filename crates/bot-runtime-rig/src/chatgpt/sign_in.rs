//! The ChatGPT sign-in by pasted redirect address (OMP `rules/auth/openai-codex.kdl:4-26`, `registry/oauth/openai-codex.ts`): the
//! page at auth.openai.com, the code exchange, and the record in the shape Rig's ChatGPT authenticator reads, so Rig refreshes it as
//! it refreshes a device-code sign-in.

use bot_runtime::PendingSignIn;
use http::{Method, Request, header::CONTENT_TYPE};
use jiff::Timestamp;
use rig_core::{
  http_client::{Bytes, DynHttpClient, Error as HttpError},
  providers::auth::AuthError,
};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::form_urlencoded;

use crate::{
  Error, Result,
  sign_in::{Authorize, claims, post},
};

/// Codex's public OAuth client.
const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";

/// The redirect address OpenAI allows for this client; the person pastes it back.
const REDIRECT_URI: &str = "http://localhost:1455/auth/callback";

/// Where a code is exchanged.
const TOKEN_URL: &str = "https://auth.openai.com/oauth/token";

/// The claim that holds the ChatGPT workspace a token draws on.
const AUTH_CLAIM: &str = "https://api.openai.com/auth";

/// auth.openai.com's sign-in page. The originator is the one Rig's ChatGPT dialect sends its requests with.
pub(crate) const AUTHORIZE: Authorize = Authorize {
  url: "https://auth.openai.com/oauth/authorize",
  client_id: CLIENT_ID,
  redirect_uri: REDIRECT_URI,
  scopes: &[
    "openid",
    "profile",
    "email",
    "offline_access",
    "api.connectors.read",
    "api.connectors.invoke",
  ],
  extra: &[
    ("id_token_add_organizations", "true"),
    ("codex_cli_simplified_flow", "true"),
    ("originator", "rig"),
  ],
};

/// The token endpoint's answer.
#[derive(Debug, Deserialize)]
struct Tokens {
  access_token: String,
  refresh_token: Option<String>,
  id_token: Option<String>,
  expires_in: Option<i64>,
}

/// A ChatGPT sign-in as Rig's ChatGPT authenticator keeps it.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Record {
  access_token: String,
  refresh_token: Option<String>,
  id_token: Option<String>,
  /// When the access token expires, in Unix seconds: its `exp` claim, else the answer's lifetime from `now`.
  expires_at: Option<i64>,
  /// The ChatGPT workspace: the access token's claim, else the ID token's.
  account_id: Option<String>,
}

impl Record {
  /// The sign-in `tokens` answered at `now`.
  fn signed_in(tokens: Tokens, now: i64) -> Self {
    let access = claims(&tokens.access_token);
    let account = |claims: &Value| {
      claims
        .get(AUTH_CLAIM)
        .and_then(|auth| auth.get("chatgpt_account_id"))
        .and_then(Value::as_str)
        .filter(|account| !account.is_empty())
        .map(str::to_owned)
    };
    let account_id = account(&access).or_else(|| tokens.id_token.as_deref().map(claims).as_ref().and_then(account));
    let expires_at = access
      .get("exp")
      .and_then(Value::as_i64)
      .or_else(|| tokens.expires_in.map(|seconds| now.saturating_add(seconds)));
    Self {
      access_token: tokens.access_token,
      refresh_token: tokens.refresh_token,
      id_token: tokens.id_token,
      expires_at,
      account_id,
    }
  }
}

/// The exchange of `code` for the browser sign-in `pending`, as a form (`registry/oauth/openai-codex.ts:160-171`).
fn exchange_request(pending: &PendingSignIn, code: &str) -> Result<Request<Bytes>, AuthError> {
  let body = form_urlencoded::Serializer::new(String::new())
    .append_pair("grant_type", "authorization_code")
    .append_pair("client_id", CLIENT_ID)
    .append_pair("code", code)
    .append_pair("code_verifier", pending.verifier.expose_secret())
    .append_pair("redirect_uri", &pending.redirect_uri)
    .finish();
  Ok(
    Request::builder()
      .method(Method::POST)
      .uri(TOKEN_URL)
      .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
      .body(Bytes::from(body))
      .map_err(HttpError::Protocol)?,
  )
}

/// Exchanges `code` for the browser sign-in `pending`: answers the sign-in's record.
///
/// # Errors
/// Returns a sign-in error when the provider refused the exchange or its answer does not read.
pub(crate) async fn exchange(http: &DynHttpClient, pending: &PendingSignIn, code: &str) -> Result<SecretString> {
  let signed_in = async {
    let tokens: Tokens = serde_json::from_slice(&post(http, exchange_request(pending, code)?).await?)?;
    Ok::<_, AuthError>(serde_json::to_string(&Record::signed_in(tokens, Timestamp::now().as_second()))?)
  };
  signed_in
    .await
    .map(SecretString::from)
    .map_err(|error| Error::SignIn(Box::new(error)))
}

#[cfg(test)]
mod tests {
  use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
  use protocol::SignInProvider;
  use serde_json::json;

  use super::*;
  use crate::sign_in::{Change, http, refresh};

  /// An unsigned JWT with `claims`.
  fn token(claims: &Value) -> String {
    format!("eyJhbGciOiJub25lIn0.{}.", BASE64_URL_SAFE_NO_PAD.encode(claims.to_string()))
  }

  /// A time far ahead, in Unix seconds.
  const LATER: i64 = 4_102_444_800;

  #[test]
  fn the_code_is_exchanged_as_a_form_with_the_verifier_and_redirect() {
    let pending = PendingSignIn {
      provider: SignInProvider::Chatgpt,
      state: "the-state".into(),
      verifier: SecretString::from("the-verifier"),
      redirect_uri: REDIRECT_URI.into(),
    };

    let request = exchange_request(&pending, "the code").expect("request");

    assert_eq!((request.method(), request.uri().to_string().as_str()), (&Method::POST, TOKEN_URL));
    assert_eq!(
      request.headers().get("content-type").and_then(|value| value.to_str().ok()),
      Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
      request.body().as_ref(),
      b"grant_type=authorization_code&client_id=app_EMoamEEZ73f0CkXaXp7hrann&code=the+code&code_verifier=the-verifier&redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback"
    );
  }

  #[test]
  fn the_account_comes_from_the_access_tokens_claim_else_the_id_tokens() {
    let workspace = |account: &str| json!({ AUTH_CLAIM: { "chatgpt_account_id": account } });
    let tokens = |access: &Value, id: Option<&Value>| Tokens {
      access_token: token(access),
      refresh_token: Some("refresh".into()),
      id_token: id.map(token),
      expires_in: Some(3600),
    };

    let from_access = Record::signed_in(tokens(&workspace("access-account"), Some(&workspace("id-account"))), 1000);
    let from_id = Record::signed_in(tokens(&json!({ "exp": LATER }), Some(&workspace("id-account"))), 1000);

    assert_eq!(
      (from_access.account_id.as_deref(), from_access.expires_at),
      (Some("access-account"), Some(4600))
    );
    assert_eq!(
      (from_id.account_id.as_deref(), from_id.expires_at),
      (Some("id-account"), Some(LATER))
    );
  }

  #[tokio::test]
  async fn rigs_chatgpt_authenticator_answers_the_record_without_a_request() {
    let access = token(&json!({ "exp": LATER, AUTH_CLAIM: { "chatgpt_account_id": "account" } }));
    let record = Record::signed_in(
      Tokens {
        access_token: access.clone(),
        refresh_token: Some("refresh".into()),
        id_token: None,
        expires_in: None,
      },
      1000,
    );

    let (answer, change) = refresh(
      SignInProvider::Chatgpt,
      serde_json::to_string(&record).expect("record"),
      &http().expect("http"),
    )
    .await;

    let context = answer.expect("a credential");
    assert_eq!(
      (context.api_key.expose(), context.account_id.as_deref(), change),
      (access.as_str(), Some("account"), Change::Unchanged)
    );
  }
}
