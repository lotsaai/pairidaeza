//! Signing people in to the providers they reach with a subscription: by device code through Rig's authenticators, or by the
//! redirect address the person pastes back from the provider's page, and a signed-in connection's credential as a run's model reads
//! it on each call: from the connection's row, held by a unit of work for the call, so a refresh is sealed again in place and a
//! sign-in the provider no longer honours is lost.

use std::{
  borrow::Cow,
  fmt::{self, Debug, Formatter, Write},
  sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use bot_runtime::{
  BrowserSignIn, ConnectionId, DeviceSignIn, Error as RuntimeError, Host, PendingSignIn, PersonId, Session, Settings, SignIn, Work,
};
use oauth2::{AuthUrl, ClientId, CsrfToken, PkceCodeChallenge, RedirectUrl, Scope, basic::BasicClient};
use protocol::{SignInMode, SignInProvider};
use rig_agent::{AgentBuilder, handlers::Handlers};
use rig_core::{
  catalog::{Catalog, ModelSpec, Transport},
  client::signed_in::{CredentialSource, SignedInModel},
  effect::HandlerKey,
  error::BoxError,
  http_client::{Bytes, DynHttpClient, Error as HttpError, HttpClientExt, Request},
  providers::{
    auth::{AuthContext, AuthError, DeviceCodeHandler, MemoryTokenStore, TokenStore},
    chatgpt::{
      PROVIDER_NAME as CHATGPT,
      auth::{AuthSource as ChatgptSource, Authenticator as Chatgpt},
    },
    copilot::{
      PROVIDER_NAME as COPILOT,
      auth::{AuthSource as CopilotSource, Authenticator as Copilot},
    },
    registry::ProviderId,
  },
  wasm_compat::WasmBoxedFuture,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use tokio::sync::oneshot;
use url::{Url, form_urlencoded};

use crate::{Error, Result, chatgpt, claude};

/// The key a run's signed-in model is registered under in its agent's handler table.
const SIGNED_IN: &str = "model:signed-in";

/// The owner of the keys a run's agent registers its own handlers under.
const OWNER: &str = "bot";

/// What Rig is told when a call's credential cannot be had: the sign-in is gone or the host failed. Rig reports it as the provider's
/// failure, so the run that made the call fails from what its [`Lapse`] holds instead.
const NO_CREDENTIAL: &str = "the connection gave no credential";

/// How many random bytes a PKCE verifier is made of (OMP `registry/oauth/pkce.ts:7`).
const VERIFIER_BYTES: u32 = 96;

/// How many random bytes a sign-in's state is made of, written as hex (OMP `registry/oauth/callback-server.ts:250`).
const STATE_BYTES: u32 = 16;

/// The HTTP client Rig shares across the process.
pub(crate) fn http() -> Result<DynHttpClient> {
  Transport::default().shared().ok_or(Error::NoHttpClient)
}

/// A sign-in error for `provider`, from Rig's own `error`.
fn failed(provider: SignInProvider) -> impl Fn(Error) -> RuntimeError + Copy {
  move |error| RuntimeError::SignIn {
    provider,
    source: Box::new(error),
  }
}

/// Starts signing a person in to `provider` in `mode`: by device code, answering once the provider gave the code with the rest of
/// the sign-in; or by pasted redirect address, answering the provider's page.
///
/// # Errors
/// Returns a sign-in error when the provider gives no code or does not offer `mode`.
pub(crate) async fn start(provider: SignInProvider, mode: SignInMode) -> Result<SignIn, RuntimeError> {
  match (mode, provider) {
    (SignInMode::DeviceCode, _) => device(provider).await.map(SignIn::Device),
    (SignInMode::RedirectUrl, SignInProvider::Claude) => browser(provider, &claude::AUTHORIZE).map(SignIn::Browser),
    (SignInMode::RedirectUrl, SignInProvider::Chatgpt) => browser(provider, &chatgpt::AUTHORIZE).map(SignIn::Browser),
    (SignInMode::RedirectUrl, SignInProvider::Copilot) => Err(failed(provider)(Error::NoBrowserSignIn)),
  }
}

/// Starts signing a person in to `provider` with a device code: answers once the provider gave the code, with the rest of the
/// sign-in, which ends with Rig's record of it.
async fn device(provider: SignInProvider) -> Result<DeviceSignIn, RuntimeError> {
  let failed = failed(provider);
  let http = http().map_err(&failed)?;
  let (shown, code) = oneshot::channel();
  let shown = Mutex::new(Some(shown));
  let handler = DeviceCodeHandler::new(move |prompt| {
    if let Some(shown) = shown.lock().unwrap_or_else(PoisonError::into_inner).take() {
      // Nobody waits for the code once the sign-in was dropped.
      let _ = shown.send(prompt);
    }
  });
  let mut signing_in = Box::pin(device_flow(provider, handler, http));
  tokio::select! {
    biased;
    shown = code => {
      let Ok(prompt) = shown else {
        return Err(failed(Error::NoDeviceCode));
      };
      Ok(DeviceSignIn {
        verification_uri: prompt.verification_uri,
        user_code: prompt.user_code,
        signed_in: Box::pin(async move { signing_in.await.map_err(failed) }),
      })
    }
    ended = &mut signing_in => Err(failed(ended.err().unwrap_or(Error::NoDeviceCode))),
  }
}

/// The device flow of `provider`, showing its code to `handler`: waits for the person, then answers the record Rig kept of the
/// sign-in under the provider's name.
async fn device_flow(provider: SignInProvider, handler: DeviceCodeHandler, http: DynHttpClient) -> Result<SecretString> {
  let store = Arc::new(MemoryTokenStore::default());
  let key = match provider {
    SignInProvider::Chatgpt => {
      Chatgpt::new(ChatgptSource::OAuth, Arc::clone(&store), handler, true)
        .sign_in_with_device_code(&http)
        .await
        .map_err(|error| Error::SignIn(Box::new(error)))?;
      CHATGPT
    }
    // Copilot signs in when it finds no GitHub token in an empty store.
    SignInProvider::Copilot => {
      Copilot::new(CopilotSource::OAuth, Arc::clone(&store), handler, true)
        .auth_context(&http)
        .await
        .map_err(|error| Error::SignIn(Box::new(error)))?;
      COPILOT
    }
    SignInProvider::Claude => return Err(Error::NoDeviceSignIn),
  };
  let record = store.load(key).await.map_err(Error::Store)?.ok_or(Error::NothingKept)?;
  Ok(SecretString::from(record))
}

/// A provider's sign-in page for a sign-in the person pastes back, and what its code is exchanged for.
#[derive(Debug)]
pub(crate) struct Authorize {
  /// The page.
  pub(crate) url: &'static str,
  /// The public client the provider knows the sign-in by.
  pub(crate) client_id: &'static str,
  /// The loopback address the provider sends the browser to; nothing listens there, the person pastes it back.
  pub(crate) redirect_uri: &'static str,
  /// The scopes asked for.
  pub(crate) scopes: &'static [&'static str],
  /// The provider's own parameters.
  pub(crate) extra: &'static [(&'static str, &'static str)],
}

/// Starts a sign-in the person completes on `provider`'s page `authorize` and pastes back: the page with a fresh state and PKCE
/// challenge, and what finishing it needs.
fn browser(provider: SignInProvider, authorize: &Authorize) -> Result<BrowserSignIn, RuntimeError> {
  let failed = failed(provider);
  let page = AuthUrl::new(authorize.url.to_owned()).map_err(|error| failed(Error::AuthorizeUrl(error)))?;
  let redirect = RedirectUrl::new(authorize.redirect_uri.to_owned()).map_err(|error| failed(Error::AuthorizeUrl(error)))?;
  let client = BasicClient::new(ClientId::new(authorize.client_id.to_owned()))
    .set_auth_uri(page)
    .set_redirect_uri(redirect);
  let (challenge, verifier) = PkceCodeChallenge::new_random_sha256_len(VERIFIER_BYTES);
  let state = state().map_err(failed)?;
  let mut request = client
    .authorize_url(|| CsrfToken::new(state.clone()))
    .add_scopes(authorize.scopes.iter().map(|scope| Scope::new((*scope).to_owned())))
    .set_pkce_challenge(challenge);
  for (name, value) in authorize.extra {
    request = request.add_extra_param(*name, *value);
  }
  let (url, _state) = request.url();
  Ok(BrowserSignIn {
    authorize_url: url.into(),
    pending: PendingSignIn {
      provider,
      state,
      verifier: SecretString::from(verifier.into_secret()),
      redirect_uri: authorize.redirect_uri.to_owned(),
    },
  })
}

/// A fresh sign-in state: random bytes as lowercase hex, drawn from `oauth2`'s generator.
fn state() -> Result<String> {
  let random = CsrfToken::new_random_len(STATE_BYTES);
  let bytes = BASE64_URL_SAFE_NO_PAD.decode(random.secret()).map_err(Error::RandomState)?;
  Ok(bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut hex, byte| {
    let _ = write!(hex, "{byte:02x}");
    hex
  }))
}

/// What a pasted value holds: a code, the state it came back with, and the error the provider's page sent instead of a code.
#[derive(Debug, Default, PartialEq, Eq)]
struct Pasted {
  code: Option<String>,
  state: Option<String>,
  error: Option<String>,
}

impl Pasted {
  /// Reads what the person pasted (OMP `registry/oauth/callback-server.ts:755-777`): an absolute URL's query; else a query with
  /// `code=` or `error=`; else `code#state`; else a bare code. Empty parts count as absent.
  fn read(pasted: &str) -> Self {
    let value = pasted.trim();
    if value.is_empty() {
      return Self::default();
    }
    if let Ok(url) = Url::parse(value) {
      return Self::of(url.query_pairs());
    }
    if value.contains("code=") || value.contains("error=") {
      let query = value.strip_prefix(['?', '#']).unwrap_or(value);
      return Self::of(form_urlencoded::parse(query.as_bytes()));
    }
    let mut parts = value.split('#');
    Self {
      code: parts.next().and_then(Self::present),
      state: parts.next().and_then(Self::present),
      error: None,
    }
  }

  /// The first `code`, `state` and `error` of a query's `pairs`.
  fn of<'a>(pairs: impl Iterator<Item = (Cow<'a, str>, Cow<'a, str>)>) -> Self {
    let mut read = Self::default();
    for (name, value) in pairs {
      let slot = match name.as_ref() {
        "code" => &mut read.code,
        "state" => &mut read.state,
        "error" => &mut read.error,
        _ => continue,
      };
      if slot.is_none() {
        *slot = Self::present(&value);
      }
    }
    read
  }

  fn present(part: &str) -> Option<String> {
    (!part.is_empty()).then(|| part.to_owned())
  }

  /// The code to exchange and the state it goes with, for the sign-in waiting with `state`: an error the page sent back with this
  /// state ends the sign-in; a value with no code, or with another state, is one to paste again. A code without a state goes with
  /// this one.
  fn code(self, provider: SignInProvider, state: &str) -> Result<(String, String), RuntimeError> {
    if let Some(error) = self.error
      && self.state.as_deref() == Some(state)
    {
      return Err(failed(provider)(Error::Refused { error }));
    }
    let code = self.code.ok_or(RuntimeError::NoSignInCode)?;
    match self.state {
      Some(other) if other != state => Err(RuntimeError::SignInState),
      _ => Ok((code, state.to_owned())),
    }
  }
}

/// Finishes the browser sign-in `pending` with the value the person `pasted`: exchanges its code and answers the provider's record
/// of the sign-in.
///
/// # Errors
/// Returns a no-code or another-state error for a value to paste again, and a sign-in error when the provider refused the sign-in
/// or the exchange.
pub(crate) async fn finish(pending: &PendingSignIn, pasted: &str) -> Result<SecretString, RuntimeError> {
  let (code, state) = Pasted::read(pasted).code(pending.provider, &pending.state)?;
  let failed = failed(pending.provider);
  let http = http().map_err(&failed)?;
  match pending.provider {
    SignInProvider::Claude => claude::exchange(&http, pending, &code, &state).await,
    SignInProvider::Chatgpt => chatgpt::exchange(&http, pending, &code).await,
    SignInProvider::Copilot => Err(Error::NoBrowserSignIn),
  }
  .map_err(failed)
}

/// Sends a token request through `http` and answers its body; a reply that is not a success is the status-bearing HTTP error Rig's
/// transports report for one.
pub(crate) async fn post(http: &DynHttpClient, request: Request<Bytes>) -> Result<Bytes, HttpError> {
  let (parts, body) = http.send(request).await?.into_parts();
  let body = body.await?;
  if parts.status.is_success() {
    Ok(body)
  } else {
    Err(HttpError::non_success_with_details(
      parts.status,
      parts.headers,
      String::from_utf8_lossy(&body).into_owned(),
    ))
  }
}

/// The claims of a JWT, `Null` when it holds none that read.
pub(crate) fn claims(token: &str) -> Value {
  token
    .split('.')
    .nth(1)
    .and_then(|payload| BASE64_URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok())
    .and_then(|payload| serde_json::from_slice(&payload).ok())
    .unwrap_or(Value::Null)
}

/// What a call through Rig did to a sign-in's record.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Change {
  /// Nothing: the credential it held was still good, or a refresh failed without ending the sign-in.
  Unchanged,
  /// It was refreshed and this record kept.
  Refreshed(String),
  /// No credential can be had without the person: the provider ended the grant, or rejected the GitHub token.
  Lost,
}

/// The credential for `provider`'s sign-in `record`, refreshed through `http` when it expired, and what that did to the record.
pub(crate) async fn refresh(provider: SignInProvider, record: String, http: &DynHttpClient) -> (Result<AuthContext, AuthError>, Change) {
  match provider {
    SignInProvider::Claude => claude::refresh(&record, http).await,
    SignInProvider::Chatgpt | SignInProvider::Copilot => refresh_through_rig(provider, record, http).await,
  }
}

/// [`refresh`] by Rig's own authenticator of `provider`. Rig signs in again only when allowed to, and here it is not: the person is
/// not there.
async fn refresh_through_rig(provider: SignInProvider, record: String, http: &DynHttpClient) -> (Result<AuthContext, AuthError>, Change) {
  let store = Arc::new(Held::new(record));
  let answer = if provider == SignInProvider::Chatgpt {
    Chatgpt::new(ChatgptSource::OAuth, Arc::clone(&store), DeviceCodeHandler::default(), false)
      .auth_context(http)
      .await
  } else {
    Copilot::new(CopilotSource::OAuth, Arc::clone(&store), DeviceCodeHandler::default(), false)
      .auth_context(http)
      .await
  };
  // Without a device flow, Rig answers its own message only when it needs the person to sign in again.
  let change = match &answer {
    Err(AuthError::Message(_)) => Change::Lost,
    _ => store.saved().map_or(Change::Unchanged, Change::Refreshed),
  };
  (answer, change)
}

/// A sign-in's record as Rig reads and saves it during one call, read from the connection's row that the call's unit of work holds.
struct Held(Mutex<Kept>);

/// The record Rig reads, and whether it saved it.
struct Kept {
  record: Option<String>,
  saved: bool,
}

impl Held {
  fn new(record: String) -> Self {
    Self(Mutex::new(Kept {
      record: Some(record),
      saved: false,
    }))
  }

  fn kept(&self) -> MutexGuard<'_, Kept> {
    self.0.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// The record Rig saved during the call, when it saved one.
  fn saved(&self) -> Option<String> {
    let kept = self.kept();
    kept.record.clone().filter(|_| kept.saved)
  }
}

impl Debug for Held {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Held").finish_non_exhaustive()
  }
}

/// One record whatever the key: Rig keeps one provider's sign-in in a store, under the provider's name.
impl TokenStore for Held {
  fn load<'a>(&'a self, _key: &'a str) -> WasmBoxedFuture<'a, Result<Option<String>, BoxError>> {
    let record = self.kept().record.clone();
    Box::pin(async move { Ok(record) })
  }

  fn save<'a>(&'a self, _key: &'a str, record: &'a str) -> WasmBoxedFuture<'a, Result<(), BoxError>> {
    let mut kept = self.kept();
    kept.record = Some(record.to_owned());
    kept.saved = true;
    drop(kept);
    Box::pin(async { Ok(()) })
  }

  fn delete<'a>(&'a self, _key: &'a str) -> WasmBoxedFuture<'a, Result<(), BoxError>> {
    let mut kept = self.kept();
    kept.record = None;
    kept.saved = true;
    drop(kept);
    Box::pin(async { Ok(()) })
  }
}

/// Why a signed-in model's call had no credential, for the run that made the call to fail with: a run's connector and the signed-in
/// models it connects share it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lapse(Arc<Mutex<Option<Error>>>);

impl Lapse {
  fn record(&self, error: Error) {
    *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
  }

  /// Why the last call had no credential, when one had none since this was last read.
  pub(crate) fn take(&self) -> Option<Error> {
    self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
  }
}

/// A person's signed-in connection, as a run's model reads its credential on each call.
pub(crate) struct SignedIn<H> {
  /// The host that keeps the sign-in.
  pub(crate) host: Arc<H>,
  /// The person whose connection it is.
  pub(crate) person: PersonId,
  /// The connection.
  pub(crate) connection: ConnectionId,
  /// The provider it is signed in to.
  pub(crate) provider: SignInProvider,
  /// Where a call that gets no credential says why.
  pub(crate) lapse: Lapse,
}

impl<H: Host> SignedIn<H> {
  /// The start of a run's agent on `model` of the provider, served through Rig's `SignedInModel` with this sign-in, over the HTTP
  /// client the provider's subscription needs: Claude's requests rewritten as Claude Code sends them, ChatGPT's with the Codex
  /// client version.
  pub(crate) fn agent(self, model: &str) -> Result<AgentBuilder> {
    let vendor = ProviderId::catalog(self.provider.as_ref()).ok_or_else(|| Error::UnsupportedProvider {
      provider: self.provider.as_ref().to_owned(),
    })?;
    // shortcut: a model Rig's catalog does not list is served with a bare spec, without its facts; list it in the catalog when one
    // is offered.
    let spec = Catalog::builtin()
      .get(vendor, model)
      .map_or_else(|| ModelSpec::new(vendor, model), |resolved| resolved.spec.clone());
    let http = match self.provider {
      SignInProvider::Claude => DynHttpClient::new(claude::Claude::new(http()?)),
      SignInProvider::Chatgpt => http()?.with_middleware(chatgpt::CodexVersion),
      SignInProvider::Copilot => http()?,
    };
    let served = SignedInModel::new(spec, self, http).map_err(|error| Error::Connect(Box::new(error)))?;
    let handlers = Handlers::default();
    handlers
      .register(SIGNED_IN, served)
      .map_err(|report| Error::Register(Box::new(report)))?;
    Ok(AgentBuilder::over_handlers(handlers, OWNER, HandlerKey::from(SIGNED_IN)))
  }

  /// Holds the connection's row for the call: reads the sign-in, refreshes it when it expired, seals the refreshed record in place,
  /// and loses a sign-in that cannot be renewed without the person. Answers the credential, or fails when the sign-in is gone or the
  /// host failed. Runs as a task of its own: a provider that rotated the refresh token has spent the old one, so a run dropped while
  /// it waits must not drop the save of the new one with it.
  async fn renew(&self, http: &DynHttpClient) -> Result<Result<AuthContext, AuthError>> {
    let renewal = Renewal {
      host: Arc::clone(&self.host),
      person: self.person,
      connection: self.connection,
      provider: self.provider,
    };
    tokio::spawn(renewal.run(http.clone())).await.map_err(Error::Renewal)?
  }
}

/// One renewal of a signed-in connection's credential, owning what it needs so it outlives the call that asked for it.
struct Renewal<H> {
  host: Arc<H>,
  person: PersonId,
  connection: ConnectionId,
  provider: SignInProvider,
}

impl<H: Host> Renewal<H> {
  /// [`SignedIn::renew`]'s work, through `http`.
  async fn run(self, http: DynHttpClient) -> Result<Result<AuthContext, AuthError>> {
    let stored = |error: H::Error| Error::Store(Box::new(error));
    let mut session = self.host.session().await.map_err(stored)?;
    let work = session.begin().await.map_err(stored)?;
    let record = work
      .sign_in(&self.person, &self.connection)
      .await
      .map_err(stored)?
      .ok_or(Error::SignInRequired)?;
    let (answer, change) = refresh(self.provider, record.expose_secret().to_owned(), &http).await;
    let lost = match change {
      Change::Unchanged => false,
      Change::Refreshed(record) => {
        work
          .keep_sign_in(&self.person, &self.connection, &SecretString::from(record))
          .await
          .map_err(stored)?;
        false
      }
      Change::Lost => {
        work.lose_sign_in(&self.person, &self.connection).await.map_err(stored)?;
        true
      }
    };
    work.commit().await.map_err(stored)?;
    if lost {
      return Err(Error::SignInRequired);
    }
    Ok(answer)
  }
}

impl<H: Host> CredentialSource for SignedIn<H> {
  /// The sign-in's credential for the call; a call that gets none records why in the run's [`Lapse`].
  async fn auth_context(&self, http: &DynHttpClient) -> Result<AuthContext, AuthError> {
    self.renew(http).await.unwrap_or_else(|lapse| {
      self.lapse.record(lapse);
      Err(AuthError::Message(NO_CREDENTIAL.to_owned()))
    })
  }
}

#[cfg(test)]
mod tests {
  use oauth2::PkceCodeVerifier;
  use serde_json::json;

  use super::*;

  /// A JWT that names no claim Rig reads; Rig reads a ChatGPT token's expiry from the record, and its account from the claims.
  const TOKEN: &str = "eyJhbGciOiJub25lIn0.e30.";

  /// A time far ahead, in Unix seconds.
  const LATER: i64 = 4_102_444_800;

  async fn refreshed(provider: SignInProvider, record: serde_json::Value) -> (Result<AuthContext, AuthError>, Change) {
    refresh(provider, record.to_string(), &http().expect("http")).await
  }

  #[tokio::test]
  async fn a_live_chatgpt_sign_in_answers_its_token_and_keeps_nothing() {
    let record = json!({ "access_token": TOKEN, "refresh_token": "refresh", "expires_at": LATER, "account_id": "account" });

    let (answer, change) = refreshed(SignInProvider::Chatgpt, record).await;

    let context = answer.expect("a credential");
    assert_eq!(
      (context.api_key.expose(), context.account_id.as_deref(), change),
      (TOKEN, Some("account"), Change::Unchanged)
    );
  }

  #[tokio::test]
  async fn an_expired_chatgpt_sign_in_without_a_refresh_token_is_lost() {
    let record = json!({ "access_token": TOKEN, "expires_at": 1 });

    let (answer, change) = refreshed(SignInProvider::Chatgpt, record).await;

    assert!(matches!(answer, Err(AuthError::Message(_))), "{answer:?}");
    assert_eq!(change, Change::Lost);
  }

  #[tokio::test]
  async fn a_copilot_sign_in_without_its_github_token_is_lost() {
    let record = json!({ "token": "tid=1", "expires_at": 1 });

    let (answer, change) = refreshed(SignInProvider::Copilot, record).await;

    assert!(matches!(answer, Err(AuthError::Message(_))), "{answer:?}");
    assert_eq!(change, Change::Lost);
  }

  /// The sign-in a pasted value is checked against.
  const STATE: &str = "0123456789abcdef0123456789abcdef";

  fn code_of(pasted: &str) -> Result<(String, String), RuntimeError> {
    Pasted::read(pasted).code(SignInProvider::Claude, STATE)
  }

  #[test]
  fn every_pasted_form_gives_its_code_and_this_sign_ins_state() {
    let forms = [
      format!("http://localhost:54545/callback?code=the-code&state={STATE}"),
      format!("  https://console.anthropic.com/oauth/code/callback?state={STATE}&code=the-code  "),
      format!("?code=the-code&state={STATE}"),
      format!("code=the-code&state={STATE}"),
      format!("the-code#{STATE}"),
      "the-code".to_owned(),
      "the-code#".to_owned(),
    ];

    for pasted in forms {
      let (code, state) = code_of(&pasted).unwrap_or_else(|error| panic!("{pasted:?}: {error}"));
      assert_eq!((code.as_str(), state.as_str()), ("the-code", STATE), "{pasted:?}");
    }
  }

  #[test]
  fn a_value_with_no_code_is_pasted_again() {
    for pasted in [
      "",
      "   ",
      "#state",
      &format!("http://localhost:54545/callback?state={STATE}"),
      "error=access_denied",
    ] {
      assert!(matches!(code_of(pasted), Err(RuntimeError::NoSignInCode)), "{pasted:?}");
    }
  }

  #[test]
  fn a_value_with_another_state_is_refused() {
    for pasted in ["the-code#another", "http://localhost:54545/callback?code=the-code&state=another"] {
      assert!(matches!(code_of(pasted), Err(RuntimeError::SignInState)), "{pasted:?}");
    }
  }

  #[test]
  fn an_error_sent_back_with_this_state_ends_the_sign_in() {
    let ended = code_of(&format!("http://localhost:54545/callback?error=access_denied&state={STATE}"));

    let Err(RuntimeError::SignIn { provider, source }) = ended else {
      panic!("{ended:?}");
    };
    assert_eq!(provider, SignInProvider::Claude);
    assert!(matches!(source.downcast_ref::<Error>(), Some(Error::Refused { error }) if error == "access_denied"));
  }

  /// The query of `url`, by name.
  fn query(url: &str) -> Vec<(String, String)> {
    Url::parse(url).expect("url").query_pairs().into_owned().collect()
  }

  fn param<'a>(query: &'a [(String, String)], name: &str) -> Option<&'a str> {
    query.iter().find(|(named, _)| named == name).map(|(_, value)| value.as_str())
  }

  #[test]
  fn a_browser_sign_in_sends_its_state_and_the_challenge_of_its_verifier() {
    let started = browser(SignInProvider::Claude, &claude::AUTHORIZE).expect("started");

    let query = query(&started.authorize_url);
    let verifier = started.pending.verifier.expose_secret();
    let challenge = PkceCodeChallenge::from_code_verifier_sha256(&PkceCodeVerifier::new(verifier.to_owned()));
    assert_eq!(param(&query, "state"), Some(started.pending.state.as_str()));
    assert!(
      started.pending.state.len() == 32
        && started
          .pending
          .state
          .bytes()
          .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
      "{}",
      started.pending.state
    );
    assert_eq!(verifier.len(), 128);
    assert_eq!(param(&query, "code_challenge"), Some(challenge.as_str()));
    assert_eq!(param(&query, "code_challenge_method"), Some("S256"));
    assert_ne!(
      browser(SignInProvider::Claude, &claude::AUTHORIZE).expect("started").pending.state,
      started.pending.state
    );
  }

  /// The page a browser sign-in to `provider` opens, and its query.
  fn page(provider: SignInProvider, authorize: &Authorize) -> (String, Vec<(String, String)>) {
    let url = browser(provider, authorize).expect("started").authorize_url;
    let query = query(&url);
    (url.split('?').next().unwrap_or_default().to_owned(), query)
  }

  #[test]
  fn the_claude_page_asks_for_the_login_scopes_and_shows_the_code() {
    let (url, query) = page(SignInProvider::Claude, &claude::AUTHORIZE);

    assert_eq!(url, "https://claude.ai/oauth/authorize");
    assert_eq!(
      ["client_id", "response_type", "redirect_uri", "code", "scope"].map(|name| param(&query, name)),
      [
        Some("9d1c250a-e61b-44d9-88ed-5944d1962f5e"),
        Some("code"),
        Some("http://localhost:54545/callback"),
        Some("true"),
        Some("org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload"),
      ]
    );
  }

  #[test]
  fn the_chatgpt_page_asks_for_codexs_scopes_and_flow() {
    let (url, query) = page(SignInProvider::Chatgpt, &chatgpt::AUTHORIZE);

    assert_eq!(url, "https://auth.openai.com/oauth/authorize");
    assert_eq!(
      [
        "client_id",
        "response_type",
        "redirect_uri",
        "scope",
        "code_challenge_method",
        "id_token_add_organizations",
        "codex_cli_simplified_flow",
        "originator",
      ]
      .map(|name| param(&query, name)),
      [
        Some("app_EMoamEEZ73f0CkXaXp7hrann"),
        Some("code"),
        Some("http://localhost:1455/auth/callback"),
        Some("openid profile email offline_access api.connectors.read api.connectors.invoke"),
        Some("S256"),
        Some("true"),
        Some("true"),
        Some("rig"),
      ]
    );
  }

  #[tokio::test]
  async fn copilot_offers_no_browser_sign_in_and_claude_no_device_code() {
    let browser = start(SignInProvider::Copilot, SignInMode::RedirectUrl).await;
    let device = start(SignInProvider::Claude, SignInMode::DeviceCode).await;

    assert!(matches!(browser, Err(RuntimeError::SignIn { .. })), "{browser:?}");
    assert!(matches!(device, Err(RuntimeError::SignIn { .. })), "{device:?}");
  }
}
