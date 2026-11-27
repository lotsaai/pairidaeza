use std::{collections::BTreeMap, sync::Arc, time::Duration};

use axum::{
  Json, Router,
  extract::{FromRef, Path, State},
  http::StatusCode,
  response::{IntoResponse, Response},
  routing::{get, patch},
};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use jsonwebtoken::{Algorithm, Validation};
use openidconnect::core::{CoreProviderMetadata, CoreUserInfoClaims};
use protocol::{Bootstrap, Document, DocumentPatch, User};
use reqwest::redirect::Policy;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::{Auth, Claims, Decoder, Error, RemoteJwksDecoder, RemoteJwksDecoderConfig, Result};

type Documents = BTreeMap<String, Document>;
type Owners = BTreeMap<(String, String), Documents>;

#[derive(Clone, Deserialize)]
struct AccessClaims {
  iss: String,
  sub: String,
}

#[derive(Clone)]
struct Api {
  decoder: Decoder<AccessClaims>,
  http: reqwest::Client,
  userinfo: String,
  fixtures: Arc<Documents>,
  owners: Arc<RwLock<Owners>>,
}

impl FromRef<Api> for Decoder<AccessClaims> {
  fn from_ref(input: &Api) -> Self {
    Arc::clone(&input.decoder)
  }
}

impl Api {
  async fn profile(&self, subject: &AccessClaims, token: &str) -> Result<User> {
    let response = self.http.get(&self.userinfo).bearer_auth(token).send().await?.error_for_status()?;
    let body = response.bytes().await?;
    let expected_subject = openidconnect::SubjectIdentifier::new(subject.sub.clone());
    let claims = CoreUserInfoClaims::from_json::<reqwest::Error>(&body, Some(&expected_subject))?;
    let email = claims
      .email()
      .map(|email| email.as_str().to_owned())
      .ok_or(Error::MissingProfile("email"))?;
    let username = claims.preferred_username().map(|name| name.as_str().to_owned());
    let name = claims
      .name()
      .and_then(|name| name.get(None))
      .map(|name| name.as_str().to_owned())
      .or_else(|| username.clone())
      .ok_or(Error::MissingProfile("name"))?;
    Ok(User {
      id: format!("{}|{}", subject.iss, subject.sub),
      name,
      email,
      email_verified: claims.email_verified().unwrap_or(false),
      picture: claims
        .picture()
        .and_then(|picture| picture.get(None))
        .map(|picture| picture.as_str().to_owned()),
      username,
      given_name: claims
        .given_name()
        .and_then(|name| name.get(None))
        .map(|name| name.as_str().to_owned()),
      family_name: claims
        .family_name()
        .and_then(|name| name.get(None))
        .map(|name| name.as_str().to_owned()),
      locale: claims.locale().map(ToString::to_string),
    })
  }

  async fn bootstrap(&self, subject: AccessClaims, token: &str) -> Result<Bootstrap> {
    let user = self.profile(&subject, token).await?;
    let mut owners = self.owners.write().await;
    let documents = owners.entry((subject.iss, subject.sub)).or_insert_with(|| (*self.fixtures).clone());
    if let Some(workspace) = documents.get_mut("workspace") {
      workspace
        .state
        .insert("account".into(), json!({"name": user.name, "email": user.email}));
    }
    Ok(Bootstrap {
      user,
      documents: documents.clone(),
    })
  }
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    match self {
      Error::SubjectMismatch => (StatusCode::UNAUTHORIZED, "the provider profile does not match the access token").into_response(),
      error => {
        tracing::error!(error = %error, "API request failed");
        (StatusCode::BAD_GATEWAY, "the identity provider request failed").into_response()
      }
    }
  }
}

async fn bootstrap(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<Bootstrap>> {
  Ok(Json(api.bootstrap(claims, bearer.token()).await?))
}

async fn profile(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<User>> {
  Ok(Json(api.profile(&claims, bearer.token()).await?))
}

async fn update_document(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(namespace): Path<String>,
  Json(patch): Json<DocumentPatch>,
) -> Response {
  let mut owners = api.owners.write().await;
  let documents = owners.entry((claims.iss, claims.sub)).or_insert_with(|| (*api.fixtures).clone());
  let Some(document) = documents.get_mut(&namespace) else {
    return StatusCode::NOT_FOUND.into_response();
  };
  if patch
    .changes
    .keys()
    .any(|key| !document.state.contains_key(key) || (namespace == "workspace" && key == "account"))
  {
    return (StatusCode::BAD_REQUEST, "Unknown or read-only document field").into_response();
  }
  if document.revision != patch.revision {
    return (StatusCode::CONFLICT, Json(document.clone())).into_response();
  }
  if !patch.changes.is_empty() {
    let Some(revision) = document.revision.checked_add(1) else {
      return StatusCode::CONFLICT.into_response();
    };
    document.state.extend(patch.changes);
    document.revision = revision;
  }
  Json(document.clone()).into_response()
}

fn fixtures() -> Result<Documents> {
  let mut documents = BTreeMap::new();
  for (name, contents) in [
    ("workspace", include_str!("../fixtures/workspace.json")),
    ("memory", include_str!("../fixtures/memory.json")),
    ("models", include_str!("../fixtures/models.json")),
    ("templates", include_str!("../fixtures/templates.json")),
    ("usage", include_str!("../fixtures/usage.json")),
    ("vault", include_str!("../fixtures/vault.json")),
    ("voice", include_str!("../fixtures/voice.json")),
    ("approvals", include_str!("../fixtures/approvals.json")),
    ("computer", include_str!("../fixtures/computer.json")),
    ("integrations", include_str!("../fixtures/integrations.json")),
  ] {
    let state: Map<String, Value> = serde_json::from_str(contents)?;
    documents.insert(name.into(), Document { revision: 0, state });
  }
  Ok(documents)
}

fn access_token_validation(issuer: &str, audience: &str) -> Validation {
  let mut validation = Validation::new(Algorithm::RS256);
  validation.algorithms = vec![Algorithm::RS256, Algorithm::RS384, Algorithm::RS512];
  validation.set_issuer(&[issuer]);
  validation.set_audience(&[audience]);
  validation.set_required_spec_claims(&["iss", "sub", "aud", "exp"]);
  validation
}

/// Builds API routes with an initialized provider JWKS cache.
///
/// # Errors
/// Returns configuration, discovery, JWKS, or fixture parsing failures before serving requests.
pub async fn application(config: &Auth) -> Result<(Router, CancellationToken)> {
  if config.project_id.trim().is_empty() {
    return Err(Error::MissingAudience);
  }
  let http = reqwest::Client::builder().redirect(Policy::none()).build()?;
  let metadata: CoreProviderMetadata = http
    .get(format!("{}/.well-known/openid-configuration", config.issuer.trim_end_matches('/')))
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
  if metadata.issuer().as_str() != config.issuer {
    return Err(Error::IssuerMismatch);
  }
  let userinfo = metadata.userinfo_endpoint().ok_or(Error::MissingUserInfo)?.as_str().to_owned();
  let validation = access_token_validation(&config.issuer, &config.project_id);
  let decoder = RemoteJwksDecoder::builder()
    .jwks_url(metadata.jwks_uri().as_str().to_owned())
    .validation(validation)
    .config(
      RemoteJwksDecoderConfig::builder()
        .cache_duration(Duration::from_secs(config.jwks_refresh_seconds))
        .build(),
    )
    .build()?;
  let shutdown = decoder.initialize().await?;
  let api = Api {
    decoder: Arc::new(decoder),
    http,
    userinfo,
    fixtures: Arc::new(fixtures()?),
    owners: Arc::new(RwLock::new(BTreeMap::new())),
  };
  Ok((
    Router::new()
      .route("/healthz", get(|| async { "ok" }))
      .route("/api/user", get(profile))
      .route("/api/data/bootstrap", get(bootstrap))
      .route("/api/data/documents/{namespace}", patch(update_document))
      .route("/openapi.json", get(|| async { Json(protocol::openapi()) }))
      .with_state(api),
    shutdown,
  ))
}

#[cfg(test)]
mod tests {
  use std::time::{SystemTime, UNIX_EPOCH};

  use super::*;
  use axum::{body::Body, http::Request};
  use http_body_util::BodyExt;
  use jsonwebtoken::{DecodingKey, EncodingKey, Header, encode};
  use tower::ServiceExt;

  const KEY: &[u8] = b"isolated-api-test-signing-key";
  const ISSUER: &str = "https://issuer.test";
  const AUDIENCE: &str = "pairidaeza-api";

  #[test]
  fn rsa_signature_is_verified_with_api_algorithm_policy() {
    // RFC 7515 Appendix A.2 uses an expired token without audience or subject.
    let token = concat!(
      "eyJhbGciOiJSUzI1NiJ9.",
      "eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFt",
      "cGxlLmNvbS9pc19yb290Ijp0cnVlfQ.",
      "cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7",
      "AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4",
      "BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K",
      "0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqv",
      "hJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrB",
      "p0igcN_IoypGlUPQGe77Rw"
    );
    let modulus = concat!(
      "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddx",
      "HmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMs",
      "D1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSH",
      "SXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdV",
      "MTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8",
      "NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ"
    );
    let key = DecodingKey::from_rsa_components(modulus, "AQAB").unwrap();
    let mut validation = access_token_validation("joe", AUDIENCE);
    validation.set_required_spec_claims(&["iss", "exp"]);
    validation.validate_aud = false;
    validation.validate_exp = false;
    let claims = jsonwebtoken::decode::<Value>(token, &key, &validation).unwrap().claims;
    assert_eq!(claims["iss"], "joe");
    validation.validate_exp = true;
    assert!(matches!(
      jsonwebtoken::decode::<Value>(token, &key, &validation).unwrap_err().kind(),
      jsonwebtoken::errors::ErrorKind::ExpiredSignature
    ));
    let forged = token.replace("eyJpc3MiOiJqb2Ui", "eyJpc3MiOiJqb2Vi");
    jsonwebtoken::decode::<Value>(&forged, &key, &validation).unwrap_err();
    let hmac = encode(
      &Header::new(Algorithm::HS256),
      &json!({"iss": "joe"}),
      &EncodingKey::from_secret(KEY),
    )
    .unwrap();
    assert!(matches!(
      jsonwebtoken::decode::<Value>(&hmac, &DecodingKey::from_secret(KEY), &validation)
        .unwrap_err()
        .kind(),
      jsonwebtoken::errors::ErrorKind::InvalidAlgorithm
    ));
  }

  fn app() -> Router {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[AUDIENCE]);
    validation.set_required_spec_claims(&["iss", "sub", "aud", "exp"]);
    let decoder = crate::LocalDecoder::new(vec![DecodingKey::from_secret(KEY)], validation).unwrap();
    let state = Api {
      decoder: Arc::new(decoder),
      http: reqwest::Client::new(),
      userinfo: "https://auth.lotsa.ai/oidc/v1/userinfo".into(),
      fixtures: Arc::new(fixtures().unwrap()),
      owners: Arc::new(RwLock::new(BTreeMap::new())),
    };
    Router::new()
      .route("/api/data/bootstrap", get(bootstrap))
      .route("/api/data/documents/{namespace}", patch(update_document))
      .with_state(state)
  }

  fn token(subject: &str, key: &[u8]) -> String {
    let expiry = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() + 300;
    encode(
      &Header::new(Algorithm::HS256),
      &json!({"iss": ISSUER, "sub": subject, "aud": AUDIENCE, "exp": expiry}),
      &EncodingKey::from_secret(key),
    )
    .unwrap()
  }

  async fn update(app: &Router, subject: &str, revision: u64, changes: Value) -> Response {
    let request = Request::builder()
      .method("PATCH")
      .uri("/api/data/documents/workspace")
      .header("authorization", format!("Bearer {}", token(subject, KEY)))
      .header("content-type", "application/json")
      .body(Body::from(
        serde_json::to_vec(&json!({"revision": revision, "changes": changes})).unwrap(),
      ))
      .unwrap();
    app.clone().oneshot(request).await.unwrap()
  }

  async fn document(response: Response) -> Document {
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
  }

  #[tokio::test]
  async fn bootstrap_requires_a_valid_bearer_token() {
    let request = Request::builder().uri("/api/data/bootstrap").body(Body::empty()).unwrap();
    assert_eq!(app().oneshot(request).await.unwrap().status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn forged_bearer_cannot_change_fixture_documents() {
    let request = Request::builder()
      .method("PATCH")
      .uri("/api/data/documents/workspace")
      .header("authorization", format!("Bearer {}", token("attacker", b"wrong-key")))
      .header("content-type", "application/json")
      .body(Body::from(r#"{"revision":0,"changes":{"appearance":"dark"}}"#))
      .unwrap();
    assert_eq!(app().oneshot(request).await.unwrap().status(), StatusCode::UNAUTHORIZED);
  }

  #[tokio::test]
  async fn owners_have_separate_documents_and_stale_writes_conflict() {
    let app = app();
    let first = update(&app, "alice", 0, json!({"appearance": "dark"})).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(document(first).await.state["appearance"], "dark");
    let second = update(&app, "bob", 0, json!({"appearance": "light"})).await;
    assert_eq!(second.status(), StatusCode::OK);
    assert_eq!(document(second).await.state["appearance"], "light");
    let stale = update(&app, "alice", 0, json!({"appearance": "system"})).await;
    assert_eq!(stale.status(), StatusCode::CONFLICT);
    let current = document(stale).await;
    assert_eq!(current.revision, 1);
    assert_eq!(current.state["appearance"], "dark");
  }

  #[tokio::test]
  async fn document_writes_cannot_replace_the_real_account() {
    let app = app();
    let response = update(
      &app,
      "alice",
      0,
      json!({"account": {"name": "Impersonated", "email": "other@example.test"}}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let valid = update(&app, "alice", 0, json!({"appearance": "dark"})).await;
    assert_eq!(valid.status(), StatusCode::OK);
    assert_eq!(document(valid).await.revision, 1);
  }
}
