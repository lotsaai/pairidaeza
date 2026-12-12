use super::*;
use crate::{
  LocalDecoder,
  api::{AccessClaims, test_cipher, test_index},
};
use axum::{
  body::{Body, to_bytes},
  http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, encode};
use pairidaezad_engine::Identity;
use protocol::{ModelChoice, ModelRole, ModelRoleChoices, User};
use serde_json::{Value, json};
use std::{env, process::Command};
use test_context::{AsyncTestContext, test_context};
use tower::ServiceExt;
use url::Url;
use uuid::{NoContext, Timestamp, Uuid};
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
  url: String,
  pool: Pool,
}

impl AsyncTestContext for Database {
  async fn setup() -> Self {
    let url = env::var("PAIRIDAEZA_TEST_DATABASE_URL").unwrap();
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
    Self {
      admin,
      name,
      url: database_url.into(),
      pool,
    }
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

/// Signs `subject` in and gives them a main model on a connection of theirs, so their messages are taken. Answers their first space.
async fn sign_in(api: &Api, subject: &str) -> String {
  let space = sign_in_without_model(api, subject).await;
  let identity = Identity::from(AccessClaims {
    iss: "issuer".into(),
    sub: subject.into(),
  });
  let saved = json!({ "provider": "openai-compatible", "baseUrl": "https://models.test/v1", "apiKey": "test-key" });
  api
    .engine
    .save_connection(
      &identity,
      "019b0a00-0000-7000-8000-000000000301",
      serde_json::from_value(saved).unwrap(),
    )
    .await
    .unwrap();
  let main = ModelRoleChoices {
    primary: Some(ModelChoice {
      provider: "openai-compatible".into(),
      model_id: "model-a".into(),
      credential_id: Some("019b0a00-0000-7000-8000-000000000301".into()),
      thinking_level: None,
    }),
    backups: Vec::new(),
  };
  api.engine.credentials.save_role(&identity, ModelRole::Main, &main).await.unwrap();
  space
}

async fn sign_in_without_model(api: &Api, subject: &str) -> String {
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

async fn api(database: &Database) -> Api {
  let mut validation = Validation::new(Algorithm::HS256);
  validation.set_audience(&[AUDIENCE]);
  let cipher = test_cipher(&database.url).await;
  Api {
    decoder: Arc::new(LocalDecoder::new(vec![DecodingKey::from_secret(KEY)], validation).unwrap()),
    http: reqwest::Client::new(),
    userinfo: "http://127.0.0.1:1/userinfo".into(),
    documents: MockDocuments::new().unwrap(),
    engine: Engine::new(
      database.pool.clone(),
      cipher.clone(),
      test_index(&cipher),
      listener(&database.url).unwrap(),
      RigRuntime::new,
    ),
    stop: CancellationToken::new(),
  }
}

#[test_context(Database)]
#[tokio::test]
async fn chat_routes_refuse_bad_requests_and_other_users_resources(database: &mut Database) {
  let api = api(database).await;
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
    ("GET", "/api/v1/sections", None),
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
    call(&app, "PATCH", &path, Some("ada"), Some(json!({ "pinned": true }))).await.0,
    StatusCode::NO_CONTENT,
    "a partial state"
  );
  assert_eq!(
    call(&app, "PATCH", "/api/v1/chats/missing/state", Some("ada"), Some(state.clone()))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(
      &app,
      "PATCH",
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
    call(&app, "PATCH", &path, Some("ada"), Some(foreign_section)).await.0,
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
  let (status, sections) = call(&app, "GET", "/api/v1/sections", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(sections, json!([created]));
  let (_, other_sections) = call(&app, "GET", "/api/v1/sections", Some("bob"), None).await;
  assert_eq!(other_sections, json!([]));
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
  assert_eq!(
    call(&app, "PATCH", &path, Some("ada"), Some(json!({ "sectionId": section_id })))
      .await
      .0,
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

/// A UUIDv7 made `seconds` from now.
fn made_in(seconds: i64) -> String {
  let unix = u64::try_from(jiff::Timestamp::now().as_second() + seconds).unwrap();
  Uuid::new_v7(Timestamp::from_unix(NoContext, unix, 0)).to_string()
}

#[test_context(Database)]
#[tokio::test]
async fn message_routes_send_once_page_stably_and_keep_other_spaces_out(database: &mut Database) {
  let api = api(database).await;
  let ada_space = sign_in(&api, "ada").await;
  sign_in(&api, "bob").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let own = chats[0]["id"].as_str().unwrap().to_owned();
  let (_, bobs) = call(&app, "GET", "/api/v1/chats", Some("bob"), None).await;
  let bobs_chat = bobs[0]["id"].as_str().unwrap().to_owned();
  let messages = format!("/api/v1/chats/{own}/messages");
  let text = |id: &str, words: &str| json!({ "id": id, "blocks": [{ "kind": "text", "text": words }] });

  for (method, path) in [
    ("GET", messages.clone()),
    ("POST", messages.clone()),
    ("DELETE", format!("{messages}/x")),
    ("DELETE", messages.clone()),
  ] {
    assert_eq!(
      call(&app, method, &path, None, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }

  let first_id = Uuid::now_v7().to_string();
  let (status, first) = call(&app, "POST", &messages, Some("ada"), Some(text(&first_id, "  Hello  "))).await;
  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(
    (
      first["id"].as_str(),
      first["threadId"].as_str(),
      first["role"].as_str(),
      first["author"]["name"].as_str()
    ),
    (Some(first_id.as_str()), Some(own.as_str()), Some("user"), Some("ada"))
  );
  assert_eq!(first["mine"], true, "the sender's own message is theirs");
  assert_eq!(first["blocks"], json!([{ "kind": "text", "text": "Hello" }]), "the text is trimmed");
  let (status, again) = call(&app, "POST", &messages, Some("ada"), Some(text(&first_id, "Hello again"))).await;
  assert_eq!((status, &again), (StatusCode::OK, &first), "a resend returns the stored message");

  let second_id = Uuid::now_v7().to_string();
  let mut reply = text(&second_id, "Reply");
  reply["replyToMessageId"] = json!(first_id);
  let (status, second) = call(&app, "POST", &messages, Some("ada"), Some(reply)).await;
  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(second["replyPreview"]["text"], "Hello");
  assert_eq!(second["replyPreview"]["mine"], true);

  let (status, page) = call(&app, "GET", &format!("{messages}?limit=1"), Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(page["messages"].as_array().unwrap().len(), 1);
  assert_eq!(
    (page["messages"][0]["id"].as_str(), page["nextCursor"].as_str()),
    (Some(second_id.as_str()), Some(second_id.as_str()))
  );
  let (_, older) = call(&app, "GET", &format!("{messages}?limit=1&before={second_id}"), Some("ada"), None).await;
  assert_eq!(
    (older["messages"][0]["id"].as_str(), &older["nextCursor"]),
    (Some(first_id.as_str()), &Value::Null)
  );

  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  assert_eq!(
    (chats[0]["preview"].as_str(), &chats[0]["time"]),
    (Some("Reply"), &second["createdAt"])
  );

  let (status, bot) = call(
    &app,
    "POST",
    "/api/v1/bots",
    Some("ada"),
    Some(json!({ "spaceId": ada_space, "definition": { "name": "Other", "color": "#123456" } })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);
  let other = format!("/api/v1/chats/{}/messages", bot["id"].as_str().unwrap());
  assert_eq!(
    call(&app, "POST", &other, Some("ada"), Some(text(&first_id, "Hello"))).await.0,
    StatusCode::CONFLICT,
    "an identifier of another thread's message is taken"
  );

  let bad = |body: Value| call(&app, "POST", &messages, Some("ada"), Some(body));
  for (why, body) in [
    ("no blocks", json!({ "id": made_in(0), "blocks": [] })),
    (
      "a block a person cannot send",
      json!({ "id": made_in(0), "blocks": [{ "kind": "meta", "text": "n" }] }),
    ),
    ("an empty text", text(&made_in(0), "   ")),
    (
      "an unknown field",
      json!({ "id": made_in(0), "blocks": [{ "kind": "text", "text": "a" }], "extra": 1 }),
    ),
    ("an identifier that is no UUID", text("nope", "a")),
    ("a UUIDv4", text("67e55044-10b1-426f-9247-bb680e5fe0c8", "a")),
    ("an identifier an hour old", text(&made_in(-3600), "a")),
    ("a reply to no message", {
      let mut body = text(&made_in(0), "a");
      body["replyToMessageId"] = json!(made_in(0));
      body
    }),
  ] {
    assert_eq!(bad(body).await.0, StatusCode::BAD_REQUEST, "{why}");
  }
  for query in ["limit=0", "limit=101", "limit=x", "before=nope", "extra=1"] {
    assert_eq!(
      call(&app, "GET", &format!("{messages}?{query}"), Some("ada"), None).await.0,
      StatusCode::BAD_REQUEST,
      "{query}"
    );
  }

  let foreign = format!("/api/v1/chats/{bobs_chat}/messages");
  for (subject, method, path, body) in [
    ("bob", "GET", messages.clone(), None),
    ("bob", "POST", messages.clone(), Some(text(&made_in(0), "Hi"))),
    ("bob", "DELETE", format!("{messages}/{first_id}"), None),
    ("bob", "DELETE", messages.clone(), None),
    ("ada", "DELETE", format!("/api/v1/chats/{bobs_chat}/messages"), None),
    ("ada", "GET", foreign, None),
    ("ada", "GET", "/api/v1/chats/missing/messages".to_owned(), None),
  ] {
    assert_eq!(
      call(&app, method, &path, Some(subject), body).await.0,
      StatusCode::NOT_FOUND,
      "{subject} {method} {path}"
    );
  }

  assert_eq!(
    call(&app, "DELETE", &format!("{messages}/{first_id}"), Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  for id in [first_id.as_str(), "nope"] {
    assert_eq!(
      call(&app, "DELETE", &format!("{messages}/{id}"), Some("ada"), None).await.0,
      StatusCode::NOT_FOUND,
      "{id}"
    );
  }
  let (_, left) = call(&app, "GET", &messages, Some("ada"), None).await;
  assert_eq!(left["messages"].as_array().unwrap().len(), 1);
  assert_eq!(
    left["messages"][0]["replyToMessageId"],
    Value::Null,
    "the reply outlives the message it answered"
  );
  assert_eq!(call(&app, "DELETE", &messages, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  let (_, cleared) = call(&app, "GET", &messages, Some("ada"), None).await;
  assert_eq!(
    cleared["messages"].as_array().unwrap().len(),
    0,
    "clearing removes the caller's messages in one request"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn search_route_refuses_bad_queries_strangers_and_finds_inflected_words(database: &mut Database) {
  let api = api(database).await;
  let ada_space = sign_in(&api, "ada").await;
  sign_in(&api, "bob").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let chat = chats[0]["id"].as_str().unwrap().to_owned();
  let id = Uuid::now_v7().to_string();
  let body = json!({ "id": id, "blocks": [{ "kind": "text", "text": "Seat math confuses people" }] });
  let (status, _) = call(&app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(body)).await;
  assert_eq!(status, StatusCode::CREATED);
  let search = format!("/api/v1/spaces/{ada_space}/search");

  let long = format!("q={}", "a".repeat(201));
  for query in [
    "q=",
    "q=%20%20",
    long.as_str(),
    "q=seat&limit=0",
    "q=seat&limit=26",
    "limit=3",
    "q=seat&extra=1",
  ] {
    assert_eq!(
      call(&app, "GET", &format!("{search}?{query}"), Some("ada"), None).await.0,
      StatusCode::BAD_REQUEST,
      "{query}"
    );
  }
  assert_eq!(
    call(&app, "GET", &format!("{search}?q=seat"), None, None).await.0,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    call(&app, "GET", &format!("{search}?q=seat"), Some("bob"), None).await.0,
    StatusCode::NOT_FOUND
  );

  let (status, found) = call(&app, "GET", &format!("{search}?q=confused&limit=1"), Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    found,
    json!({ "hits": [{
      "threadId": chat,
      "messageId": id,
      "snippet": "Seat math confuses people",
      "createdAt": found["hits"][0]["createdAt"],
    }]})
  );
}

/// The router of an API where `ada` has signed in.
async fn ada_app(database: &Database) -> Router {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  api.router()
}

fn credential() -> Value {
  json!({ "provider": "openai-compatible", "baseUrl": "https://api.example.com/v1", "apiKey": "sk-test" })
}

#[test_context(Database)]
#[tokio::test]
async fn saving_a_model_credential_answers_no_content(database: &mut Database) {
  let app = ada_app(database).await;
  let (status, body) = call(
    &app,
    "PUT",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000401",
    Some("ada"),
    Some(credential()),
  )
  .await;
  assert_eq!((status, body), (StatusCode::NO_CONTENT, Value::Null));
}

#[test_context(Database)]
#[tokio::test]
async fn deleting_a_model_credential_answers_no_content(database: &mut Database) {
  let app = ada_app(database).await;
  let status = call(
    &app,
    "DELETE",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000401",
    Some("ada"),
    None,
  )
  .await
  .0;
  assert_eq!(status, StatusCode::NO_CONTENT);
}

#[test_context(Database)]
#[tokio::test]
async fn a_model_credential_with_an_unknown_field_is_a_bad_request(database: &mut Database) {
  let app = ada_app(database).await;
  let mut body = credential();
  body["extra"] = json!(1);
  let status = call(
    &app,
    "PUT",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000401",
    Some("ada"),
    Some(body),
  )
  .await
  .0;
  assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test_context(Database)]
#[tokio::test]
async fn a_model_credential_with_a_blank_key_is_a_bad_request(database: &mut Database) {
  let app = ada_app(database).await;
  let mut body = credential();
  body["apiKey"] = json!("   ");
  let status = call(
    &app,
    "PUT",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000401",
    Some("ada"),
    Some(body),
  )
  .await
  .0;
  assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test_context(Database)]
#[tokio::test]
async fn a_model_credential_with_a_malformed_id_is_a_bad_request(database: &mut Database) {
  let app = ada_app(database).await;
  let status = call(&app, "PUT", "/api/v1/me/credentials/bad%20id", Some("ada"), Some(credential()))
    .await
    .0;
  assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test_context(Database)]
#[tokio::test]
async fn saving_a_model_credential_without_a_bearer_token_is_unauthorized(database: &mut Database) {
  let app = ada_app(database).await;
  let status = call(
    &app,
    "PUT",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000401",
    None,
    Some(credential()),
  )
  .await
  .0;
  assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[test_context(Database)]
#[tokio::test]
async fn following_a_chat_without_a_bearer_token_is_unauthorized(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let chat = chats[0]["id"].as_str().unwrap().to_owned();

  let status = call(&app, "GET", &format!("/api/v1/chats/{chat}/events"), None, None).await.0;

  assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[test_context(Database)]
#[tokio::test]
async fn following_another_spaces_chat_is_not_found(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  sign_in(&api, "bob").await;
  let app = api.router();
  let (_, bobs) = call(&app, "GET", "/api/v1/chats", Some("bob"), None).await;
  let bobs_chat = bobs[0]["id"].as_str().unwrap().to_owned();

  let status = call(&app, "GET", &format!("/api/v1/chats/{bobs_chat}/events?after=0"), Some("ada"), None)
    .await
    .0;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

#[test_context(Database)]
#[tokio::test]
async fn a_message_from_someone_with_no_model_is_refused(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let chat = chats[0]["id"].as_str().unwrap().to_owned();
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": "Hello" }] });

  let status = call(&app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(message))
    .await
    .0;

  assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Ada, signed in with a model, and her first chat with a message sent to it, whose run is queued. Answers the router, her space and
/// the chat.
async fn waiting_chat(database: &Database) -> (Router, String, String) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let chat = chats[0]["id"].as_str().unwrap().to_owned();
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": "Hello" }] });
  let sent = call(&app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(message)).await;
  assert_eq!(sent.0, StatusCode::CREATED);
  (app, space, chat)
}

#[test_context(Database)]
#[tokio::test]
async fn stopping_a_chat_leaves_it_with_no_run_that_works(database: &mut Database) {
  let (app, _, chat) = waiting_chat(database).await;

  let status = call(&app, "POST", &format!("/api/v1/chats/{chat}/stop"), Some("ada"), None).await.0;

  let (_, page) = call(&app, "GET", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), None).await;
  assert_eq!((status, page["runs"].as_array().map(Vec::len)), (StatusCode::NO_CONTENT, Some(0)));
}

#[test_context(Database)]
#[tokio::test]
async fn retrying_a_run_that_did_not_fail_is_a_conflict(database: &mut Database) {
  let (app, _, chat) = waiting_chat(database).await;
  let (_, page) = call(&app, "GET", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), None).await;
  let run = page["runs"][0]["id"].as_str().unwrap().to_owned();

  let status = call(&app, "POST", &format!("/api/v1/chats/{chat}/runs/{run}/retry"), Some("ada"), None)
    .await
    .0;

  assert_eq!(status, StatusCode::CONFLICT);
}

#[test_context(Database)]
#[tokio::test]
async fn retrying_a_run_the_chat_does_not_have_is_not_found(database: &mut Database) {
  let (app, _, chat) = waiting_chat(database).await;
  let run = Uuid::now_v7();

  let status = call(&app, "POST", &format!("/api/v1/chats/{chat}/runs/{run}/retry"), Some("ada"), None)
    .await
    .0;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Sends `text` to `chat` as Ada, then stops the chat, so its run settles as cancelled.
async fn send_and_stop(app: &Router, chat: &str, text: &str) {
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": text }] });
  let sent = call(app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(message)).await;
  assert_eq!(sent.0, StatusCode::CREATED);
  let stopped = call(app, "POST", &format!("/api/v1/chats/{chat}/stop"), Some("ada"), None).await;
  assert_eq!(stopped.0, StatusCode::NO_CONTENT);
}

/// The threads of a runs list, in its order.
fn listed_threads(runs: &Value) -> Vec<String> {
  runs
    .as_array()
    .unwrap()
    .iter()
    .map(|run| run["threadId"].as_str().unwrap().to_owned())
    .collect()
}

/// Ada's router, space and two chats of hers: the default bot's, and a second bot's.
async fn ada_two_chats(database: &Database) -> (Router, String, String, String) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  let app = api.router();
  let bot = json!({ "spaceId": space, "definition": { "name": "Second", "color": "#123456" } });
  let (status, created) = call(&app, "POST", "/api/v1/bots", Some("ada"), Some(bot)).await;
  assert_eq!(status, StatusCode::CREATED);
  let second = created["id"].as_str().unwrap().to_owned();
  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let default = bots.as_array().unwrap().iter().find(|bot| bot["isDefault"] == json!(true)).unwrap()["id"]
    .as_str()
    .unwrap()
    .to_owned();
  (app, space, default, second)
}

#[test_context(Database)]
#[tokio::test]
async fn active_runs_list_a_queued_run_and_recent_runs_a_stopped_one(database: &mut Database) {
  let (app, space, waiting, stopped) = ada_two_chats(database).await;
  send_and_stop(&app, &stopped, "Stop this").await;
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": "Keep this" }] });
  call(
    &app,
    "POST",
    &format!("/api/v1/chats/{waiting}/messages"),
    Some("ada"),
    Some(message),
  )
  .await;

  let (_, active) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=active"),
    Some("ada"),
    None,
  )
  .await;
  let (_, recent) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=recent"),
    Some("ada"),
    None,
  )
  .await;

  assert_eq!(
    (listed_threads(&active).contains(&waiting), listed_threads(&recent)),
    (true, vec![stopped])
  );
}

#[test_context(Database)]
#[tokio::test]
async fn recent_runs_list_each_chat_once_with_its_latest_prompt(database: &mut Database) {
  let (app, space, chat, _) = ada_two_chats(database).await;
  send_and_stop(&app, &chat, "First words").await;
  send_and_stop(&app, &chat, "Second   words\non two lines").await;

  let (_, recent) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=recent"),
    Some("ada"),
    None,
  )
  .await;

  let shown: Vec<_> = recent.as_array().unwrap().iter().map(|run| run["promptSnippet"].clone()).collect();
  assert_eq!(shown, vec![json!("Second words on two lines")]);
}

#[test_context(Database)]
#[tokio::test]
async fn recent_runs_of_a_status_find_an_older_run_in_it(database: &mut Database) {
  let (app, space, chat, _) = ada_two_chats(database).await;
  send_and_stop(&app, &chat, "Fails later").await;
  let (_, first) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=recent"),
    Some("ada"),
    None,
  )
  .await;
  let failed = first[0]["runId"].as_str().unwrap().to_owned();
  send_and_stop(&app, &chat, "Stopped after").await;
  let client = database.pool.get().await.unwrap();
  client
    .execute(
      "UPDATE runs SET status = 'failed' WHERE id = $1",
      &[&Uuid::parse_str(&failed).unwrap()],
    )
    .await
    .unwrap();

  let (_, recent) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=recent&status=failed"),
    Some("ada"),
    None,
  )
  .await;

  assert_eq!(recent[0]["runId"], json!(failed));
}

#[test_context(Database)]
#[tokio::test]
async fn a_status_the_filter_does_not_list_answers_no_runs(database: &mut Database) {
  let (app, space, _) = waiting_chat(database).await;

  let (status, active) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=active&status=cancelled"),
    Some("ada"),
    None,
  )
  .await;

  assert_eq!((status, active), (StatusCode::OK, json!([])));
}

#[test_context(Database)]
#[tokio::test]
async fn recent_runs_keep_the_twenty_chats_of_the_space_that_settled_last(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  sign_in(&api, "bob").await;
  let app = api.router();
  for n in 0..20 {
    let bot = json!({ "spaceId": space, "definition": { "name": format!("Bot {n}"), "color": "#123456" } });
    let (_, created) = call(&app, "POST", "/api/v1/bots", Some("ada"), Some(bot)).await;
    send_and_stop(&app, created["id"].as_str().unwrap(), "Settle").await;
  }
  let (_, bobs) = call(&app, "GET", "/api/v1/chats", Some("bob"), None).await;
  let bobs_chat = bobs[0]["id"].as_str().unwrap().to_owned();
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": "Bob's" }] });
  call(
    &app,
    "POST",
    &format!("/api/v1/chats/{bobs_chat}/messages"),
    Some("bob"),
    Some(message),
  )
  .await;
  call(&app, "POST", &format!("/api/v1/chats/{bobs_chat}/stop"), Some("bob"), None).await;

  let (_, recent) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=recent"),
    Some("ada"),
    None,
  )
  .await;

  let threads = listed_threads(&recent);
  assert_eq!((threads.len(), threads.contains(&bobs_chat)), (20, false));
}

#[test_context(Database)]
#[tokio::test]
async fn a_routine_runs_activity_shows_its_instruction(database: &mut Database) {
  let (app, routine) = ada_routine(database).await;
  let run = call(
    &app,
    "POST",
    &format!("{routine}/runs"),
    Some("ada"),
    Some(json!({ "id": Uuid::now_v7().to_string() })),
  )
  .await;
  assert_eq!(run.0, StatusCode::CREATED);
  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let space = bots[0]["spaceId"].as_str().unwrap().to_owned();

  let (_, active) = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{space}/runs?filter=active"),
    Some("ada"),
    None,
  )
  .await;

  assert_eq!(active[0]["promptSnippet"], json!("Summarize the news"));
}

#[test_context(Database)]
#[tokio::test]
async fn another_spaces_runs_are_not_found(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  let bobs = sign_in(&api, "bob").await;
  let app = api.router();

  let listed = call(&app, "GET", &format!("/api/v1/spaces/{bobs}/runs?filter=active"), Some("ada"), None)
    .await
    .0;
  let followed = call(&app, "GET", &format!("/api/v1/spaces/{bobs}/activity/events"), Some("ada"), None)
    .await
    .0;

  assert_eq!((listed, followed), (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND));
}

#[test_context(Database)]
#[tokio::test]
async fn a_space_uses_its_own_models_once_one_is_saved_and_forgets_them_when_told(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  let app = api.router();
  let models = format!("/api/v1/spaces/{space}/models");
  let choice = json!({ "provider": "openai-compatible", "modelId": "model-b", "credentialId": "019b0a00-0000-7000-8000-000000000301" });
  let saved = call(
    &app,
    "PUT",
    &format!("{models}/main"),
    Some("ada"),
    Some(json!({ "primary": choice, "backups": [] })),
  )
  .await
  .0;
  let (_, own) = call(&app, "GET", &models, Some("ada"), None).await;

  let reset = call(&app, "PUT", &models, Some("ada"), Some(json!({ "overridden": false })))
    .await
    .0;

  let (_, followed) = call(&app, "GET", &models, Some("ada"), None).await;
  assert_eq!((saved, reset), (StatusCode::NO_CONTENT, StatusCode::NO_CONTENT));
  assert_eq!(
    (own["overridden"].clone(), own["roles"]["main"]["primary"]["modelId"].clone()),
    (json!(true), json!("model-b"))
  );
  assert_eq!(
    (followed["overridden"].clone(), followed["roles"]["main"]["primary"].clone()),
    (json!(false), Value::Null)
  );
}

#[test_context(Database)]
#[tokio::test]
async fn another_spaces_models_are_not_found(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  let bobs = sign_in(&api, "bob").await;
  let app = api.router();

  let status = call(&app, "GET", &format!("/api/v1/spaces/{bobs}/models"), Some("ada"), None)
    .await
    .0;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A routine's settings as a request sends them, at `revision` when it is a save.
fn routine_body(name: &str, crons: &[&str], timezone: &str, revision: Option<u64>) -> Value {
  let mut body = json!({ "name": name, "instruction": "Summarize the news", "crons": crons, "timezone": timezone, "active": true });
  if let Some(revision) = revision {
    body["revision"] = json!(revision);
  }
  body
}

/// Ada, signed in with a model, and her default bot. Answers the router and the bot's routines path.
async fn ada_routines(database: &Database) -> (Router, String) {
  let app = ada_app(database).await;
  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let bot = bots[0]["id"].as_str().unwrap().to_owned();
  (app, format!("/api/v1/bots/{bot}/routines"))
}

/// Ada's router and the path of a routine she created on her default bot.
async fn ada_routine(database: &Database) -> (Router, String) {
  let (app, routines) = ada_routines(database).await;
  let (status, routine) = call(
    &app,
    "POST",
    &routines,
    Some("ada"),
    Some(routine_body("Morning news", &["0 8 * * *"], "Europe/Berlin", None)),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);
  let id = routine["id"].as_str().unwrap().to_owned();
  (app, format!("/api/v1/routines/{id}"))
}

#[test_context(Database)]
#[tokio::test]
async fn a_routine_with_a_bad_cron_is_a_bad_request(database: &mut Database) {
  let (app, routines) = ada_routines(database).await;

  let status = call(
    &app,
    "POST",
    &routines,
    Some("ada"),
    Some(routine_body("Morning news", &["every morning"], "Europe/Berlin", None)),
  )
  .await
  .0;

  assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test_context(Database)]
#[tokio::test]
async fn a_routine_in_an_unknown_time_zone_is_a_bad_request(database: &mut Database) {
  let (app, routines) = ada_routines(database).await;

  let status = call(
    &app,
    "POST",
    &routines,
    Some("ada"),
    Some(routine_body("Morning news", &["0 8 * * *"], "Europe/Atlantis", None)),
  )
  .await
  .0;

  assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[test_context(Database)]
#[tokio::test]
async fn listing_routines_without_a_bearer_token_is_unauthorized(database: &mut Database) {
  let (app, routines) = ada_routines(database).await;

  let status = call(&app, "GET", &routines, None, None).await.0;

  assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[test_context(Database)]
#[tokio::test]
async fn another_spaces_routine_is_not_found(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "bob").await;
  let app = api.router();
  let (_, routine) = ada_routine(database).await;

  let status = call(&app, "GET", &routine, Some("bob"), None).await.0;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

#[test_context(Database)]
#[tokio::test]
async fn a_routine_id_that_is_no_uuid_is_not_found(database: &mut Database) {
  let app = ada_app(database).await;

  let status = call(&app, "GET", "/api/v1/routines/morning-news", Some("ada"), None).await.0;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

#[test_context(Database)]
#[tokio::test]
async fn saving_a_routine_at_a_stale_revision_answers_the_routine_as_it_is_now(database: &mut Database) {
  let (app, routine) = ada_routine(database).await;
  let first = routine_body("Evening news", &["0 18 * * *"], "Europe/Berlin", Some(0));
  assert_eq!(call(&app, "PUT", &routine, Some("ada"), Some(first)).await.0, StatusCode::OK);

  let stale = routine_body("Noon news", &["0 12 * * *"], "Europe/Berlin", Some(0));
  let (status, current) = call(&app, "PUT", &routine, Some("ada"), Some(stale)).await;

  assert_eq!(
    (status, current["name"].clone(), current["revision"].clone()),
    (StatusCode::CONFLICT, json!("Evening news"), json!(1))
  );
}

#[test_context(Database)]
#[tokio::test]
async fn running_a_routine_now_twice_with_one_id_makes_one_run(database: &mut Database) {
  let (app, routine) = ada_routine(database).await;
  let run = json!({ "id": Uuid::now_v7().to_string() });

  let first = call(&app, "POST", &format!("{routine}/runs"), Some("ada"), Some(run.clone()))
    .await
    .0;
  let again = call(&app, "POST", &format!("{routine}/runs"), Some("ada"), Some(run)).await.0;

  let (_, history) = call(&app, "GET", &format!("{routine}/runs"), Some("ada"), None).await;
  assert_eq!(
    (first, again, history.as_array().map(Vec::len)),
    (StatusCode::CREATED, StatusCode::OK, Some(1))
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_routines_history_pages_newest_first_before_a_run(database: &mut Database) {
  let (app, routine) = ada_routine(database).await;
  let runs = [made_in(-3), made_in(-2), made_in(-1)];
  for run in &runs {
    let status = call(&app, "POST", &format!("{routine}/runs"), Some("ada"), Some(json!({ "id": run })))
      .await
      .0;
    assert_eq!(status, StatusCode::CREATED);
  }

  let (_, newest) = call(&app, "GET", &format!("{routine}/runs?limit=2"), Some("ada"), None).await;
  let (_, older) = call(&app, "GET", &format!("{routine}/runs?before={}", runs[1]), Some("ada"), None).await;

  let ids = |page: &Value| page.as_array().unwrap().iter().map(|run| run["id"].clone()).collect::<Vec<_>>();
  assert_eq!(
    (ids(&newest), ids(&older)),
    (vec![json!(runs[2]), json!(runs[1])], vec![json!(runs[0])])
  );
}
