use super::*;
use crate::{LocalDecoder, api::AccessClaims};
use axum::{
  body::{Body, to_bytes},
  http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, encode};
use protocol::User;
use serde_json::{Value, json};
use std::{env, process::Command};
use test_context::{AsyncTestContext, test_context};
use tower::ServiceExt;
use url::Url;
use uuid::Uuid;
const KEY: &[u8] = b"isolated-api-test-signing-key";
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

/// A migrated PostgreSQL database per test, dropped at teardown.
struct Database {
  admin: Pool,
  name: String,
  pool: Pool,
}

impl AsyncTestContext for Database {
  async fn setup() -> Self {
    let url = env::var("PAIRIDAEZA_DATABASE_URL").unwrap();
    let admin = postgres_pool(&url).unwrap();
    let client = admin.get().await.unwrap();
    let name = format!("route_test_{}", Uuid::now_v7().simple());
    client.batch_execute(&format!("CREATE DATABASE \"{name}\"")).await.unwrap();
    let mut database_url = Url::parse(&url).unwrap();
    database_url.set_path(&name);
    let status = Command::new("mise")
      .args(["run", "migration:run"])
      .env("DATABASE_URL", database_url.as_str())
      .status();
    if !matches!(status, Ok(exit) if exit.success()) {
      client.batch_execute(&format!("DROP DATABASE \"{name}\"")).await.unwrap();
      panic!("migration:run failed: {status:?}");
    }
    drop(client);
    let pool = postgres_pool(database_url.as_str()).unwrap();
    Self { admin, name, pool }
  }

  async fn teardown(self) {
    self.pool.close();
    drop(self.pool);
    self
      .admin
      .get()
      .await
      .unwrap()
      .batch_execute(&format!("DROP DATABASE \"{}\" WITH (FORCE)", self.name))
      .await
      .unwrap();
  }
}

fn token(subject: &str) -> String {
  encode(
    &Header::new(Algorithm::HS256),
    &json!({ "iss": "issuer", "sub": subject, "aud": AUDIENCE, "exp": 4_102_444_800_u64 }),
    &EncodingKey::from_secret(KEY),
  )
  .unwrap()
}

/// A request through the router; the body is JSON when the answer is, else null.
async fn call(app: &Router, method: &str, path: &str, subject: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
  let mut request = Request::builder().method(method).uri(path);
  if let Some(subject) = subject {
    request = request.header("authorization", format!("Bearer {}", token(subject)));
  }
  let body = match body {
    Some(body) => {
      request = request.header("content-type", "application/json");
      Body::from(body.to_string())
    }
    None => Body::empty(),
  };
  let response = app.clone().oneshot(request.body(body).unwrap()).await.unwrap();
  let status = response.status();
  let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
  (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn sign_in(api: &Api, subject: &str) -> String {
  let claims = AccessClaims {
    iss: "issuer".into(),
    sub: subject.into(),
  };
  let profile: User = serde_json::from_value(json!({
    "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
  }))
  .unwrap();
  api.organizations(&claims, &profile).await.unwrap()[0].spaces[0].id.clone()
}

#[test_context(Database)]
#[tokio::test]
async fn chat_routes_refuse_bad_requests_and_other_users_resources(database: &mut Database) {
  let mut validation = Validation::new(Algorithm::HS256);
  validation.set_audience(&[AUDIENCE]);
  let api = Api {
    decoder: Arc::new(LocalDecoder::new(vec![DecodingKey::from_secret(KEY)], validation).unwrap()),
    http: reqwest::Client::new(),
    userinfo: "http://127.0.0.1:1/userinfo".into(),
    pool: database.pool.clone(),
    documents: MockDocuments::new().unwrap(),
  };
  let ada_space = sign_in(&api, "ada").await;
  let bob_space = sign_in(&api, "bob").await;
  let app = api.router();

  let (status, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(chats.as_array().unwrap().len(), 1);
  assert_eq!(chats[0]["title"], "Assistant");
  let own = chats[0]["id"].as_str().unwrap().to_owned();
  let (_, bobs) = call(&app, "GET", "/api/v1/chats", Some("bob"), None).await;
  let bobs_chat = bobs[0]["id"].as_str().unwrap().to_owned();
  let state = json!({ "pinned": true, "archived": false, "unread": false, "unreadMarker": null, "snoozedUntil": null, "sectionId": null });

  for (method, path, body) in [
    ("GET", "/api/v1/chats", None),
    (
      "POST",
      "/api/v1/groups",
      Some(json!({ "spaceId": ada_space, "name": "G", "botIds": [own, bobs_chat] })),
    ),
    ("PUT", "/api/v1/chats/order", Some(json!({ "chatIds": [own] }))),
    ("PUT", "/api/v1/sections/x", Some(json!({ "name": "S" }))),
    ("DELETE", "/api/v1/chats/x", None),
  ] {
    assert_eq!(
      call(&app, method, path, None, body).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }

  let group = |name: &str, bot_ids: Value| json!({ "spaceId": ada_space, "name": name, "botIds": bot_ids });
  for (body, why) in [
    (group("Crew", json!([own])), "one bot"),
    (group("Crew", json!([own, own])), "the same bot twice"),
    (group("  ", json!([own, bobs_chat])), "a blank name"),
    (group(&"x".repeat(81), json!([own, bobs_chat])), "a long name"),
    (
      json!({ "spaceId": ada_space, "name": "Crew", "botIds": [own, bobs_chat], "extra": 1 }),
      "an unknown field",
    ),
    (json!({ "name": "Crew" }), "a missing field"),
  ] {
    assert_eq!(
      call(&app, "POST", "/api/v1/groups", Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  assert_eq!(
    call(
      &app,
      "POST",
      "/api/v1/groups",
      Some("ada"),
      Some(group("Crew", json!([own, bobs_chat])))
    )
    .await
    .0,
    StatusCode::BAD_REQUEST,
    "a bot of another space"
  );
  assert_eq!(
    call(
      &app,
      "POST",
      "/api/v1/groups",
      Some("ada"),
      Some(json!({ "spaceId": bob_space, "name": "Crew", "botIds": [own, bobs_chat] }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "a space the caller is not in"
  );
  assert_eq!(
    call(
      &app,
      "POST",
      "/api/v1/groups/missing/bots",
      Some("ada"),
      Some(json!({ "botId": own }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );

  assert_eq!(
    call(
      &app,
      "PUT",
      "/api/v1/chats/order",
      Some("ada"),
      Some(json!({ "chatIds": [own, own] }))
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    call(
      &app,
      "PUT",
      "/api/v1/chats/order",
      Some("ada"),
      Some(json!({ "chatIds": [bobs_chat] }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "PUT", "/api/v1/chats/order", Some("ada"), Some(json!({ "chatIds": [own] })))
      .await
      .0,
    StatusCode::NO_CONTENT
  );

  let path = format!("/api/v1/chats/{own}/state");
  assert_eq!(
    call(&app, "PUT", &path, Some("ada"), Some(json!({ "pinned": true }))).await.0,
    StatusCode::BAD_REQUEST,
    "a partial state"
  );
  assert_eq!(
    call(&app, "PUT", "/api/v1/chats/missing/state", Some("ada"), Some(state.clone()))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(
      &app,
      "PUT",
      &format!("/api/v1/chats/{bobs_chat}/state"),
      Some("ada"),
      Some(state.clone())
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "another user's chat"
  );
  let mut foreign_section = state.clone();
  foreign_section["sectionId"] = json!("missing");
  assert_eq!(
    call(&app, "PUT", &path, Some("ada"), Some(foreign_section)).await.0,
    StatusCode::BAD_REQUEST
  );

  assert_eq!(
    call(&app, "DELETE", &format!("/api/v1/chats/{own}"), Some("ada"), None).await.0,
    StatusCode::CONFLICT,
    "a bot's own chat"
  );
  assert_eq!(
    call(&app, "DELETE", "/api/v1/chats/missing", Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "DELETE", &format!("/api/v1/chats/{bobs_chat}"), Some("ada"), None)
      .await
      .0,
    StatusCode::NOT_FOUND
  );

  let section = |space: &str, name: &str| json!({ "spaceId": space, "name": name });
  assert_eq!(
    call(&app, "POST", "/api/v1/sections", Some("ada"), Some(section(&ada_space, "  ")))
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    call(&app, "POST", "/api/v1/sections", Some("ada"), Some(section(&bob_space, "Ops")))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "PUT", "/api/v1/sections/missing", Some("ada"), Some(json!({ "name": "Ops" })))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "DELETE", "/api/v1/sections/missing", Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );

  let (status, created) = call(&app, "POST", "/api/v1/sections", Some("ada"), Some(section(&ada_space, "  Ops  "))).await;
  assert_eq!((status, created["name"].as_str()), (StatusCode::CREATED, Some("Ops")));
  let section_id = created["id"].as_str().unwrap().to_owned();
  assert_eq!(
    call(
      &app,
      "PUT",
      &format!("/api/v1/sections/{section_id}"),
      Some("bob"),
      Some(json!({ "name": "Stolen" }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "DELETE", &format!("/api/v1/sections/{section_id}"), Some("bob"), None)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  let mut sectioned = state.clone();
  sectioned["sectionId"] = json!(section_id);
  assert_eq!(
    call(&app, "PUT", &path, Some("ada"), Some(sectioned)).await.0,
    StatusCode::NO_CONTENT
  );
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  assert_eq!(
    (chats[0]["pinned"].as_bool(), chats[0]["sectionId"].as_str()),
    (Some(true), Some(section_id.as_str()))
  );
  assert_eq!(
    call(&app, "DELETE", &format!("/api/v1/sections/{section_id}"), Some("ada"), None)
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  assert_eq!(chats[0]["sectionId"], Value::Null);
}
