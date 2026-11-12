use super::*;
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, encode};
use test_context::{AsyncTestContext, test_context};
use tower::ServiceExt;
const KEY: &[u8] = b"isolated-api-test-signing-key";
const ISSUER: &str = "https://issuer.test";
const AUDIENCE: &str = "pairidaeza-api";

struct TestApi {
  app: Router,
}

impl AsyncTestContext for TestApi {
  async fn setup() -> Self {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[AUDIENCE]);
    validation.set_required_spec_claims(&["iss", "sub", "aud", "exp"]);
    let decoder = crate::LocalDecoder::new(vec![DecodingKey::from_secret(KEY)], validation).unwrap();
    let api = Api {
      decoder: Arc::new(decoder),
      http: reqwest::Client::new(),
      userinfo: "https://auth.lotsa.ai/oidc/v1/userinfo".into(),
    };
    let mock = MockApi::new(api.clone()).unwrap();
    Self {
      app: api.router().merge(mock.router()),
    }
  }
}

fn token(subject: &str, key: &[u8]) -> String {
  let expiry = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .unwrap()
    .as_secs()
    + 300;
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

#[test_context(TestApi)]
#[tokio::test]
async fn bootstrap_requires_a_valid_bearer_token(ctx: &mut TestApi) {
  let request = Request::builder().uri("/api/data/bootstrap").body(Body::empty()).unwrap();
  assert_eq!(ctx.app.clone().oneshot(request).await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

#[test_context(TestApi)]
#[tokio::test]
async fn forged_bearer_cannot_change_fixture_documents(ctx: &mut TestApi) {
  let request = Request::builder()
    .method("PATCH")
    .uri("/api/data/documents/workspace")
    .header("authorization", format!("Bearer {}", token("attacker", b"wrong-key")))
    .header("content-type", "application/json")
    .body(Body::from(r#"{"revision":0,"changes":{"appearance":"dark"}}"#))
    .unwrap();
  assert_eq!(ctx.app.clone().oneshot(request).await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

#[test_context(TestApi)]
#[tokio::test]
async fn owners_have_separate_documents_and_stale_writes_conflict(ctx: &mut TestApi) {
  let app = ctx.app.clone();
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

#[test_context(TestApi)]
#[tokio::test]
async fn document_writes_cannot_replace_the_real_account(ctx: &mut TestApi) {
  let app = ctx.app.clone();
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

#[test_context(TestApi)]
#[tokio::test]
async fn document_writes_cannot_replace_bots(ctx: &mut TestApi) {
  let response = update(&ctx.app.clone(), "alice", 0, json!({"bots": []})).await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[test_context(TestApi)]
#[tokio::test]
async fn real_profile_requires_a_valid_bearer_token(ctx: &mut TestApi) {
  let request = Request::builder().uri("/api/user").body(Body::empty()).unwrap();
  assert_eq!(ctx.app.clone().oneshot(request).await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

#[test_context(TestApi)]
#[tokio::test]
async fn public_health_remains_accessible(ctx: &mut TestApi) {
  let request = Request::builder().uri("/healthz").body(Body::empty()).unwrap();
  let response = ctx.app.clone().oneshot(request).await.unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), "ok");
}
