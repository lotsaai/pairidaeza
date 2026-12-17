use super::*;
use crate::{
  EmailSettings, EmailTransportKind, LocalDecoder,
  api::{AccessClaims, test_cipher, test_index, test_mail, test_settings},
};
use axum::{
  body::{Body, to_bytes},
  http::{HeaderMap, Request, StatusCode},
  routing::get,
};
use deadpool_postgres::Pool;
use email_kit::message::Mailbox;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, encode};
use pairidaezad_engine::{Identity, Mail};
use protocol::{CredentialPath, ModelChoicePatch, ModelRole, ModelRolePatch, Organization, User};
use secrecy::SecretString;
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
      &CredentialPath {
        id: "019b0a00-0000-7000-8000-000000000301".into(),
      },
      serde_json::from_value(saved).unwrap(),
    )
    .await
    .unwrap();
  let main = ModelRolePatch {
    primary: Some(Some(ModelChoicePatch {
      provider: "openai-compatible".into(),
      model_id: "model-a".into(),
      credential_id: Some("019b0a00-0000-7000-8000-000000000301".into()),
      thinking_level: None,
    })),
    ..ModelRolePatch::default()
  };
  api
    .engine
    .credentials
    .save_role(&identity, ModelRole::Main, &main, None)
    .await
    .unwrap();
  space
}

/// Records `subject` as a sign-in does, with a profile made up for the test, and answers their organizations.
async fn organizations(api: &Api, subject: &str) -> Vec<Organization> {
  let identity = Identity::from(AccessClaims {
    iss: "issuer".into(),
    sub: subject.into(),
  });
  let profile: User = serde_json::from_value(json!({
    "id": subject, "name": subject, "email": format!("{subject}@example.com"), "emailVerified": true
  }))
  .unwrap();
  let user_id = api.engine.sign_in(&identity, &profile).await.unwrap();
  api.engine.tenancy.organizations(user_id).await.unwrap()
}

async fn sign_in_without_model(api: &Api, subject: &str) -> String {
  organizations(api, subject).await[0].spaces[0].id.clone()
}

async fn api(database: &Database) -> Api {
  api_sending(database, test_mail()).await
}

async fn api_sending(database: &Database, mail: Mail) -> Api {
  api_with(database, mail, test_settings(Admins::new(["admin@example.com"]))).await
}

async fn api_with(database: &Database, mail: Mail, settings: Settings) -> Api {
  let mut validation = Validation::new(Algorithm::HS256);
  validation.set_audience(&[AUDIENCE]);
  let cipher = test_cipher(&database.url).await;
  Api {
    decoder: Arc::new(LocalDecoder::new(vec![DecodingKey::from_secret(KEY)], validation).unwrap()),
    documents: MockDocuments::new().unwrap(),
    engine: Engine::new(
      database.pool.clone(),
      cipher.clone(),
      test_index(&cipher),
      listener(&database.url).unwrap(),
      mail,
      settings,
      RigRuntime::new,
    ),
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

  assert_eq!(status, StatusCode::BAD_REQUEST);
}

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

async fn send_and_stop(app: &Router, chat: &str, text: &str) {
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": text }] });
  let sent = call(app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(message)).await;
  assert_eq!(sent.0, StatusCode::CREATED);
  let stopped = call(app, "POST", &format!("/api/v1/chats/{chat}/stop"), Some("ada"), None).await;
  assert_eq!(stopped.0, StatusCode::NO_CONTENT);
}

fn listed_threads(runs: &Value) -> Vec<String> {
  runs
    .as_array()
    .unwrap()
    .iter()
    .map(|run| run["threadId"].as_str().unwrap().to_owned())
    .collect()
}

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
async fn a_space_starts_its_own_models_from_the_accounts_and_forgets_them_when_told(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  let app = api.router();
  let models = format!("/api/v1/spaces/{space}/models");
  let choice = json!({ "provider": "openai-compatible", "modelId": "model-b", "credentialId": "019b0a00-0000-7000-8000-000000000301" });
  let save = || json!({ "primary": choice, "requireActiveOverride": true });
  let refused = call(&app, "PUT", &format!("{models}/main"), Some("ada"), Some(save())).await.0;
  let turned_on = call(&app, "PUT", &models, Some("ada"), Some(json!({ "overridden": true }))).await.0;
  let (_, copied) = call(&app, "GET", &models, Some("ada"), None).await;
  let saved = call(&app, "PUT", &format!("{models}/main"), Some("ada"), Some(save())).await.0;
  let (_, own) = call(&app, "GET", &models, Some("ada"), None).await;

  let reset = call(&app, "PUT", &models, Some("ada"), Some(json!({ "overridden": false })))
    .await
    .0;

  let (_, followed) = call(&app, "GET", &models, Some("ada"), None).await;
  assert_eq!(
    (refused, turned_on, saved, reset),
    (
      StatusCode::CONFLICT,
      StatusCode::NO_CONTENT,
      StatusCode::NO_CONTENT,
      StatusCode::NO_CONTENT
    )
  );
  assert_eq!(
    copied["roles"]["main"]["primary"]["modelId"],
    json!("model-a"),
    "the space starts from the account's models"
  );
  assert_eq!(
    (own["overridden"].clone(), own["roles"]["main"]["primary"]["modelId"].clone()),
    (json!(true), json!("model-b"))
  );
  assert_eq!(
    (followed["overridden"].clone(), followed["roles"]["main"]["primary"].clone()),
    (json!(false), Value::Null)
  );
}

async fn refusal(app: &Router, method: &str, path: &str, body: Value) -> (StatusCode, String) {
  let request = Request::builder()
    .method(method)
    .uri(path)
    .header("authorization", format!("Bearer {}", token("ada")))
    .header("content-type", "application/json")
    .body(Body::from(body.to_string()))
    .unwrap();
  let response = app.clone().oneshot(request).await.unwrap();
  let status = response.status();
  let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
  (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[test_context(Database)]
#[tokio::test]
async fn a_role_choice_must_run_as_chosen_on_one_of_the_callers_connections(database: &mut Database) {
  let app = ada_app(database).await;
  let connection = "019b0a00-0000-7000-8000-000000000301";
  let save =
    async |role: &str, choice: Value| refusal(&app, "PUT", &format!("/api/v1/me/models/{role}"), json!({ "primary": choice })).await;

  let unconnected = save("main", json!({ "provider": "anthropic", "modelId": "claude-sonnet-5-5" })).await;
  let thinking = save(
    "main",
    json!({ "provider": "openai-compatible", "modelId": "model-a", "credentialId": connection, "thinkingLevel": "high" }),
  )
  .await;
  let blind = save(
    "computer",
    json!({ "provider": "openai-compatible", "modelId": "model-a", "credentialId": connection }),
  )
  .await;

  assert_eq!(
    unconnected,
    (StatusCode::BAD_REQUEST, "Connect that model provider first".to_owned())
  );
  assert_eq!(thinking, (StatusCode::BAD_REQUEST, "Thinking level must be one of: off".to_owned()));
  assert_eq!(blind, (StatusCode::BAD_REQUEST, "Choose a model that can see images".to_owned()));
}

#[test_context(Database)]
#[tokio::test]
async fn a_role_offers_the_catalog_models_of_connected_providers_and_computer_use_only_those_that_see(database: &mut Database) {
  let app = ada_app(database).await;
  let openai = json!({ "provider": "openai", "apiKey": "sk-openai" });
  let saved = call(
    &app,
    "PUT",
    "/api/v1/me/credentials/019b0a00-0000-7000-8000-000000000302",
    Some("ada"),
    Some(openai),
  )
  .await
  .0;

  let (_, main) = call(&app, "GET", "/api/v1/me/model-roles/main/models", Some("ada"), None).await;
  let (_, computer) = call(&app, "GET", "/api/v1/me/model-roles/computer/models", Some("ada"), None).await;

  assert_eq!(saved, StatusCode::NO_CONTENT);
  let main = main.as_array().unwrap();
  let computer = computer.as_array().unwrap();
  assert!(
    main.iter().any(|model| model["provider"] == "openai"),
    "the catalog's models of a connected provider"
  );
  assert!(!computer.is_empty() && computer.len() < main.len());
  assert!(
    computer
      .iter()
      .all(|model| model["facts"]["images"] == true && main.contains(model))
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_bot_or_routine_model_needs_a_connection_that_runs_it(database: &mut Database) {
  let app = ada_app(database).await;
  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let bot = &bots[0];
  let definition = json!({ "name": "Assistant", "color": "#F5A03C", "model": { "provider": "anthropic", "id": "claude-sonnet-5-5" } });
  let unconnected_bot = refusal(
    &app,
    "PUT",
    &format!("/api/v1/bots/{}", bot["id"].as_str().unwrap()),
    json!({ "revision": bot["revision"], "definition": definition }),
  )
  .await;
  let routines = format!("/api/v1/bots/{}/routines", bot["id"].as_str().unwrap());
  let with = |model: Value| {
    let mut body = routine_body("Morning news", &["0 8 * * *"], "Europe/Berlin", None);
    body.as_object_mut().unwrap().extend(model.as_object().unwrap().clone());
    body
  };
  let half = refusal(&app, "POST", &routines, with(json!({ "modelProvider": "anthropic" }))).await;
  let unconnected_routine = refusal(
    &app,
    "POST",
    &routines,
    with(json!({ "modelProvider": "anthropic", "modelId": "claude-sonnet-5-5" })),
  )
  .await;
  let (created, routine) = call(
    &app,
    "POST",
    &routines,
    Some("ada"),
    Some(with(
      json!({ "modelProvider": "openai-compatible", "modelId": "model-a", "thinkingLevel": "off" }),
    )),
  )
  .await;

  assert_eq!(
    unconnected_bot,
    (StatusCode::BAD_REQUEST, "Connect that model provider first".to_owned())
  );
  assert_eq!(
    half,
    (
      StatusCode::BAD_REQUEST,
      "Model provider and model id must both be set or both cleared".to_owned()
    )
  );
  assert_eq!(unconnected_routine.0, StatusCode::BAD_REQUEST);
  assert_eq!(created, StatusCode::CREATED);
  assert_eq!(
    (
      routine["modelProvider"].clone(),
      routine["modelId"].clone(),
      routine["thinkingLevel"].clone()
    ),
    (json!("openai-compatible"), json!("model-a"), json!("off"))
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_space_says_what_runs_and_a_disconnect_says_what_it_takes(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in(&api, "ada").await;
  let app = api.router();

  let (_, setup) = call(&app, "GET", &format!("/api/v1/spaces/{space}/model-setup"), Some("ada"), None).await;
  let (_, preview) = call(
    &app,
    "GET",
    "/api/v1/me/models/disconnect-preview?credentialId=019b0a00-0000-7000-8000-000000000301",
    Some("ada"),
    None,
  )
  .await;

  assert_eq!(
    (
      setup["needsModel"].clone(),
      setup["defaultModel"].clone(),
      setup["defaultCredentialId"].clone()
    ),
    (json!(false), json!("model-a"), json!("019b0a00-0000-7000-8000-000000000301"))
  );
  assert_eq!(
    (preview["mainModel"].clone(), preview["otherChoice"].clone()),
    (json!(true), json!(false))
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

const SEALED: &str = "019b0a00-0000-7000-8000-000000000501";

fn sealed_connection() -> Value {
  json!({
    "provider": "openai-compatible",
    "label": "Work",
    "baseUrl": "https://models.example.com/v1",
    "apiKey": "sk-sealed-key",
    "settings": {
      "endpointName": "Work endpoint",
      "apiProtocol": "chat-completions",
      "modelId": "model-sealed",
      "enabledModelIds": ["model-sealed"],
    },
  })
}

#[test_context(Database)]
#[tokio::test]
async fn reading_models_without_a_bearer_token_is_unauthorized(database: &mut Database) {
  let app = ada_app(database).await;
  let connection_models = format!("/api/v1/me/models/{SEALED}/models");
  let mut statuses = Vec::new();
  for path in ["/api/v1/me/models", connection_models.as_str(), "/api/v1/models/catalog"] {
    statuses.push(call(&app, "GET", path, None, None).await.0);
  }

  assert_eq!(statuses, [StatusCode::UNAUTHORIZED; 3]);
}

#[test_context(Database)]
#[tokio::test]
async fn another_users_connection_lists_no_models(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let saved = call(
    &app,
    "PUT",
    &format!("/api/v1/me/credentials/{SEALED}"),
    Some("ada"),
    Some(sealed_connection()),
  )
  .await
  .0;

  let listed = call(&app, "GET", &format!("/api/v1/me/models/{SEALED}/models"), Some("bob"), None)
    .await
    .0;

  assert_eq!((saved, listed), (StatusCode::NO_CONTENT, StatusCode::NOT_FOUND));
}

#[test_context(Database)]
#[tokio::test]
async fn a_connections_settings_are_read_back_as_they_were_saved(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.router();
  call(
    &app,
    "PUT",
    &format!("/api/v1/me/credentials/{SEALED}"),
    Some("ada"),
    Some(sealed_connection()),
  )
  .await;

  let (status, models) = call(&app, "GET", "/api/v1/me/models", Some("ada"), None).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    models,
    json!({
      "connections": [{
        "id": SEALED,
        "provider": "openai-compatible",
        "label": "Work",
        "hasKey": true,
        "authKind": "api_key",
        "baseUrl": "https://models.example.com/v1",
        "endpointName": "Work endpoint",
        "apiProtocol": "chat-completions",
        "modelId": "model-sealed",
        "enabledModelIds": ["model-sealed"],
      }],
      "roles": {
        "main": { "primary": null, "backups": [] },
        "approval": { "primary": null, "backups": [] },
        "computer": { "primary": null, "backups": [] },
      },
      "deploymentPrimary": null,
    })
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_stored_connection_shows_neither_its_key_nor_its_settings(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  call(
    &api.router(),
    "PUT",
    &format!("/api/v1/me/credentials/{SEALED}"),
    Some("ada"),
    Some(sealed_connection()),
  )
  .await;
  let client = database.pool.get().await.unwrap();

  let columns: Vec<String> = client
    .query(
      "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'model_credentials' ORDER BY column_name",
      &[],
    )
    .await
    .unwrap()
    .iter()
    .map(|row| row.get(0))
    .collect();
  let row = client
    .query_one(
      "SELECT provider, label, base_url, encode(secret, 'escape') FROM model_credentials",
      &[],
    )
    .await
    .unwrap();

  assert_eq!(
    columns,
    [
      "base_url",
      "created_at",
      "id",
      "label",
      "provider",
      "secret",
      "updated_at",
      "user_id"
    ]
  );
  assert_eq!(
    (row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, String>(2)),
    ("openai-compatible".into(), "Work".into(), "https://models.example.com/v1".into())
  );
  let secret: String = row.get(3);
  for plain in ["sk-sealed-key", "model-sealed", "Work endpoint", "chat-completions"] {
    assert!(!secret.contains(plain), "the stored secret shows {plain}");
  }
}

#[test_context(Database)]
#[tokio::test]
async fn a_signed_in_caller_reads_the_catalog_of_providers_the_server_calls(database: &mut Database) {
  let app = ada_app(database).await;

  let (status, catalog) = call(&app, "GET", "/api/v1/models/catalog", Some("ada"), None).await;

  assert_eq!(status, StatusCode::OK);
  let ids: Vec<&str> = catalog["providers"]
    .as_array()
    .unwrap()
    .iter()
    .map(|provider| provider["id"].as_str().unwrap())
    .collect();
  for provider in ["chatgpt", "anthropic", "openai", "openai-compatible"] {
    assert!(ids.contains(&provider), "{provider} is not listed");
  }
  let anthropic = catalog["providers"]
    .as_array()
    .unwrap()
    .iter()
    .find(|provider| provider["id"] == "anthropic")
    .unwrap();
  assert_eq!(anthropic["signIn"], "claude");
  assert!(!catalog["presets"].as_array().unwrap().is_empty());
}

async fn compatible_endpoint() -> String {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = listener.local_addr().unwrap();
  let app = Router::new().route(
    "/v1/models",
    get(|headers: HeaderMap| async move {
      if headers.get("authorization").and_then(|value| value.to_str().ok()) != Some("Bearer sk-probe") {
        return (StatusCode::UNAUTHORIZED, axum::Json(json!({ "error": { "message": "no key" } })));
      }
      (
        StatusCode::OK,
        axum::Json(json!({ "object": "list", "data": [
          { "id": "model-a", "object": "model", "created": 0, "owned_by": "local" },
          { "id": "model-b", "object": "model", "created": 0, "owned_by": "local" },
        ] })),
      )
    }),
  );
  tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
  format!("http://{address}/v1")
}

#[test_context(Database)]
#[tokio::test]
async fn a_probe_lists_an_endpoints_models_with_the_key_given_or_a_saved_connections(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let base_url = compatible_endpoint().await;
  let mut saved = sealed_connection();
  saved["baseUrl"] = json!(base_url);
  saved["apiKey"] = json!("sk-probe");
  call(&app, "PUT", &format!("/api/v1/me/credentials/{SEALED}"), Some("ada"), Some(saved)).await;
  let probe = |body: Value, who: &'static str| {
    let app = app.clone();
    async move { call(&app, "POST", "/api/v1/models/probe", Some(who), Some(body)).await }
  };

  let (typed, typed_models) = probe(json!({ "baseUrl": base_url, "apiKey": "sk-probe" }), "ada").await;
  let (stored, stored_models) = probe(json!({ "baseUrl": base_url, "credentialId": SEALED }), "ada").await;
  let foreign = probe(json!({ "baseUrl": base_url, "credentialId": SEALED }), "bob").await.0;
  let refused = probe(json!({ "baseUrl": base_url }), "ada").await.0;
  let malformed = probe(json!({ "baseUrl": "ftp://example.com" }), "ada").await.0;

  let ids = |models: &Value| {
    models
      .as_array()
      .unwrap()
      .iter()
      .map(|model| model["id"].clone())
      .collect::<Vec<_>>()
  };
  assert_eq!((typed, stored), (StatusCode::OK, StatusCode::OK));
  assert_eq!(ids(&typed_models), [json!("model-a"), json!("model-b")]);
  assert_eq!(ids(&stored_models), ids(&typed_models));
  assert_eq!(
    (foreign, refused, malformed),
    (StatusCode::NOT_FOUND, StatusCode::BAD_GATEWAY, StatusCode::BAD_REQUEST)
  );
}

async fn organization_of(api: &Api, subject: &str) -> String {
  organizations(api, subject).await[0].id.clone()
}

#[test_context(Database)]
#[tokio::test]
async fn an_organizations_models_are_shared_by_its_admins_and_hidden_from_others(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let organization = organization_of(&api, "ada").await;
  let app = api.router();
  let path = format!("/api/v1/organizations/{organization}/models");
  let body = json!({ "label": "Team", "provider": "openai", "modelId": "gpt-team", "apiKey": "sk-team-key" });
  let mut short = body.clone();
  short["apiKey"] = json!("short");

  let added = call(&app, "POST", &path, Some("ada"), Some(body.clone())).await.0;
  let short_key = call(&app, "POST", &path, Some("ada"), Some(short)).await.0;
  let foreign_add = call(&app, "POST", &path, Some("bob"), Some(body)).await.0;
  let foreign_read = call(&app, "GET", &path, Some("bob"), None).await.0;
  let (read, models) = call(&app, "GET", &path, Some("ada"), None).await;
  let id = models["connections"][0]["id"].as_str().unwrap().to_owned();
  let selected = call(&app, "PUT", &format!("{path}/selected"), Some("ada"), Some(json!({ "id": id })))
    .await
    .0;
  let unknown = call(
    &app,
    "PUT",
    &format!("{path}/selected"),
    Some("ada"),
    Some(json!({ "id": "019b0a00-0000-7000-8000-000000000999" })),
  )
  .await
  .0;
  let after_select = call(&app, "GET", &path, Some("ada"), None).await.1;
  let removed = call(&app, "DELETE", &format!("{path}/{id}"), Some("ada"), None).await.0;
  let after_remove = call(&app, "GET", &path, Some("ada"), None).await.1;

  assert_eq!(
    (added, short_key, foreign_add, foreign_read, read),
    (
      StatusCode::CREATED,
      StatusCode::BAD_REQUEST,
      StatusCode::NOT_FOUND,
      StatusCode::NOT_FOUND,
      StatusCode::OK
    )
  );
  assert_eq!(models["connections"], json!([{ "id": id, "label": "Team" }]));
  assert_eq!(models["canManage"], true);
  assert!(!models.to_string().contains("sk-team-key"));
  assert_eq!((selected, unknown), (StatusCode::NO_CONTENT, StatusCode::BAD_REQUEST));
  assert_eq!(after_select["selectedId"], json!(id));
  assert_eq!(removed, StatusCode::NO_CONTENT);
  assert_eq!(after_remove, json!({ "connections": [], "selectedId": null, "canManage": true }));
}

#[test_context(Database)]
#[tokio::test]
async fn only_admins_set_the_deployment_model_which_people_without_their_own_see(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "admin").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let path = "/api/v1/admin/deployment-model";
  let body = json!({ "provider": "openai", "modelId": "chat-latest", "apiKey": "sk-deployment-key" });

  let foreign_read = call(&app, "GET", path, Some("bob"), None).await.0;
  let foreign_set = call(&app, "PUT", path, Some("bob"), Some(body.clone())).await.0;
  let unknown_model = call(
    &app,
    "PUT",
    path,
    Some("admin"),
    Some(json!({ "provider": "openai", "modelId": "nope", "apiKey": "k" })),
  )
  .await
  .0;
  let (empty_status, empty) = call(&app, "GET", path, Some("admin"), None).await;
  let (set_status, set) = call(&app, "PUT", path, Some("admin"), Some(body)).await;
  let bobs = call(&app, "GET", "/api/v1/me/models", Some("bob"), None).await.1;
  let (cleared_status, cleared) = call(&app, "PUT", path, Some("admin"), Some(json!({ "provider": null }))).await;
  let bobs_after = call(&app, "GET", "/api/v1/me/models", Some("bob"), None).await.1;

  assert_eq!(
    (foreign_read, foreign_set, unknown_model, empty_status, set_status, cleared_status),
    (
      StatusCode::FORBIDDEN,
      StatusCode::FORBIDDEN,
      StatusCode::BAD_REQUEST,
      StatusCode::OK,
      StatusCode::OK,
      StatusCode::OK
    )
  );
  assert_eq!((&empty["provider"], &empty["keySaved"]), (&Value::Null, &json!(false)));
  assert!(
    empty["providers"]
      .as_array()
      .unwrap()
      .iter()
      .any(|provider| provider["id"] == "openai")
  );
  assert_eq!(
    (&set["provider"], &set["modelId"], &set["keySaved"]),
    (&json!("openai"), &json!("chat-latest"), &json!(true))
  );
  assert!(!set.to_string().contains("sk-deployment-key"));
  assert_eq!(bobs["deploymentPrimary"], json!({ "provider": "openai", "modelId": "chat-latest" }));
  assert_eq!((&cleared["provider"], &cleared["keySaved"]), (&Value::Null, &json!(false)));
  assert_eq!(bobs_after["deploymentPrimary"], Value::Null);
}

#[test_context(Database)]
#[tokio::test]
async fn the_media_models_offered_are_what_the_callers_connections_make(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.router();
  call(
    &app,
    "PUT",
    &format!("/api/v1/me/credentials/{SEALED}"),
    Some("ada"),
    Some(json!({ "provider": "openai", "label": "OpenAI", "apiKey": "sk-openai" })),
  )
  .await;

  let (read, media) = call(&app, "GET", "/api/v1/me/models/media", Some("ada"), None).await;
  let refused = call(
    &app,
    "PUT",
    "/api/v1/me/models/media/image",
    Some("ada"),
    Some(json!({ "credentialId": SEALED, "modelId": "not-an-image-model" })),
  )
  .await
  .0;
  let (saved, after) = call(
    &app,
    "PUT",
    "/api/v1/me/models/media/image",
    Some("ada"),
    Some(json!({ "credentialId": SEALED, "modelId": "gpt-image-2" })),
  )
  .await;
  let unauthorized = call(&app, "GET", "/api/v1/me/models/media", None, None).await.0;

  assert_eq!(
    (read, refused, saved, unauthorized),
    (StatusCode::OK, StatusCode::BAD_REQUEST, StatusCode::OK, StatusCode::UNAUTHORIZED)
  );
  assert!(
    media["image"]["options"]
      .as_array()
      .unwrap()
      .iter()
      .any(|option| option["modelId"] == "gpt-image-2")
  );
  assert_eq!(media["video"], json!({ "options": [], "selected": null }));
  assert_eq!(
    after["image"]["selected"],
    json!({ "credentialId": SEALED, "modelId": "gpt-image-2" })
  );
}

const SUBSCRIPTION: &str = "019b0a00-0000-7000-8000-000000000601";

fn sign_in_body(provider: &str) -> Value {
  json!({ "provider": provider, "credentialId": SUBSCRIPTION, "label": "Subscription" })
}

#[test_context(Database)]
#[tokio::test]
async fn signing_in_to_a_provider_with_no_sign_in_or_for_a_malformed_connection_is_a_bad_request(database: &mut Database) {
  let app = ada_app(database).await;
  let mut malformed = sign_in_body("copilot");
  malformed["credentialId"] = json!("subscription-1");
  let mut statuses = Vec::new();
  for body in [sign_in_body("anthropic"), malformed] {
    statuses.push(call(&app, "POST", "/api/v1/me/model-sign-ins", Some("ada"), Some(body)).await.0);
  }

  assert_eq!(statuses, [StatusCode::BAD_REQUEST; 2]);
}

#[test_context(Database)]
#[tokio::test]
async fn a_sign_in_in_a_way_its_provider_does_not_offer_is_a_bad_request(database: &mut Database) {
  let app = ada_app(database).await;
  let mut statuses = Vec::new();
  for (provider, mode) in [("claude", "device_code"), ("copilot", "redirect_url")] {
    let mut body = sign_in_body(provider);
    body["mode"] = json!(mode);
    statuses.push(call(&app, "POST", "/api/v1/me/model-sign-ins", Some("ada"), Some(body)).await.0);
  }

  assert_eq!(statuses, [StatusCode::BAD_REQUEST; 2]);
}

async fn browser_sign_in(database: &Database, provider: &str) -> (Router, Value, Vec<(String, String)>) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let mut body = sign_in_body(provider);
  body["mode"] = json!("redirect_url");
  let (status, started) = call(&app, "POST", "/api/v1/me/model-sign-ins", Some("ada"), Some(body)).await;
  assert_eq!(status, StatusCode::CREATED, "{started}");
  let page = Url::parse(started["authorizeUrl"].as_str().unwrap()).unwrap();
  let query = page.query_pairs().into_owned().collect();
  (app, started, query)
}

fn query_param<'a>(query: &'a [(String, String)], name: &str) -> &'a str {
  query
    .iter()
    .find(|(named, _)| named == name)
    .map(|(_, value)| value.as_str())
    .unwrap()
}

#[test_context(Database)]
#[tokio::test]
async fn a_claude_sign_in_answers_its_page_and_waits_for_a_pasted_value_naming_its_state(database: &mut Database) {
  let (app, started, query) = browser_sign_in(database, "claude").await;
  let path = format!("/api/v1/me/model-sign-ins/{}", started["id"].as_str().unwrap());
  let finish = format!("{path}/finish");
  let state = query_param(&query, "state");
  let unknown = format!("/api/v1/me/model-sign-ins/{}/finish", Uuid::now_v7());
  let pasted = |value: String| Some(json!({ "pasted": value }));

  let answers = [
    call(
      &app,
      "POST",
      &finish,
      Some("ada"),
      pasted(format!("http://localhost:54545/callback?state={state}")),
    )
    .await
    .0,
    call(&app, "POST", &finish, Some("ada"), pasted("the-code#another-state".to_owned()))
      .await
      .0,
    call(&app, "POST", &finish, Some("bob"), pasted(format!("the-code#{state}")))
      .await
      .0,
    call(&app, "POST", &unknown, Some("ada"), pasted(format!("the-code#{state}")))
      .await
      .0,
  ];
  let (status, waiting) = call(&app, "GET", &path, Some("ada"), None).await;

  assert_eq!(
    (
      started["mode"].as_str(),
      started["provider"].as_str(),
      started["expiresInSeconds"].as_u64()
    ),
    (Some("redirect_url"), Some("claude"), Some(900))
  );
  assert!(
    started["authorizeUrl"]
      .as_str()
      .unwrap()
      .starts_with("https://claude.ai/oauth/authorize?"),
    "{started}"
  );
  assert_eq!(
    answers,
    [
      StatusCode::BAD_REQUEST,
      StatusCode::CONFLICT,
      StatusCode::NOT_FOUND,
      StatusCode::NOT_FOUND
    ]
  );
  assert_eq!((status, waiting), (StatusCode::OK, json!({ "status": "pending" })));
}

#[test_context(Database)]
#[tokio::test]
async fn an_error_sent_back_with_its_state_ends_a_claude_sign_in(database: &mut Database) {
  let (app, started, query) = browser_sign_in(database, "claude").await;
  let path = format!("/api/v1/me/model-sign-ins/{}", started["id"].as_str().unwrap());
  let finish = format!("{path}/finish");
  let state = query_param(&query, "state");
  let refused = json!({ "pasted": format!("http://localhost:54545/callback?error=access_denied&state={state}") });

  let (ended, _) = call(&app, "POST", &finish, Some("ada"), Some(refused)).await;
  let (read, read_state) = call(&app, "GET", &path, Some("ada"), None).await;
  let (again, _) = call(
    &app,
    "POST",
    &finish,
    Some("ada"),
    Some(json!({ "pasted": format!("the-code#{state}") })),
  )
  .await;

  assert_eq!(ended, StatusCode::BAD_GATEWAY);
  assert_eq!((read, read_state["status"].as_str()), (StatusCode::OK, Some("error")));
  assert_eq!(again, StatusCode::NOT_FOUND);
}

#[test_context(Database)]
#[tokio::test]
async fn a_chatgpt_sign_in_by_pasted_address_answers_its_page_and_refuses_another_state(database: &mut Database) {
  let (app, started, query) = browser_sign_in(database, "chatgpt").await;
  let finish = format!("/api/v1/me/model-sign-ins/{}/finish", started["id"].as_str().unwrap());

  let (status, _) = call(
    &app,
    "POST",
    &finish,
    Some("ada"),
    Some(json!({ "pasted": "http://localhost:1455/auth/callback?code=the-code&state=another-state" })),
  )
  .await;

  assert!(
    started["authorizeUrl"]
      .as_str()
      .unwrap()
      .starts_with("https://auth.openai.com/oauth/authorize?"),
    "{started}"
  );
  assert_eq!(query_param(&query, "client_id"), "app_EMoamEEZ73f0CkXaXp7hrann");
  assert_eq!(status, StatusCode::CONFLICT);
}

fn routine_body(name: &str, crons: &[&str], timezone: &str, revision: Option<u64>) -> Value {
  let mut body = json!({ "name": name, "instruction": "Summarize the news", "crons": crons, "timezone": timezone, "active": true });
  if let Some(revision) = revision {
    body["revision"] = json!(revision);
  }
  body
}

async fn ada_routines(database: &Database) -> (Router, String) {
  let app = ada_app(database).await;
  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let bot = bots[0]["id"].as_str().unwrap().to_owned();
  (app, format!("/api/v1/bots/{bot}/routines"))
}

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

async fn call_bytes(app: &Router, method: &str, path: &str, subject: Option<&str>, body: Vec<u8>) -> (StatusCode, Vec<u8>) {
  let mut request = Request::builder()
    .method(method)
    .uri(path)
    .header("content-type", "application/zip");
  if let Some(subject) = subject {
    request = request.header("authorization", format!("Bearer {}", token(subject)));
  }
  let response = app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
  let status = response.status();
  (status, to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec())
}

#[test_context(Database)]
#[tokio::test]
async fn account_routes_need_a_bearer_token(database: &mut Database) {
  let app = api(database).await.router();
  for (method, path) in [
    ("GET", "/api/v1/me/profile"),
    ("PUT", "/api/v1/me/profile"),
    ("GET", "/api/v1/me/preferences"),
    ("PATCH", "/api/v1/me/preferences"),
    ("GET", "/api/v1/me/trusted-sites"),
    ("POST", "/api/v1/me/trusted-sites"),
    ("DELETE", "/api/v1/me/trusted-sites/example.com"),
    ("GET", "/api/v1/me/api-keys"),
    ("POST", "/api/v1/me/api-keys"),
    ("DELETE", "/api/v1/me/api-keys/019b0a00-0000-7000-8000-000000000001"),
    ("GET", "/api/v1/me/mcp-clients"),
    ("DELETE", "/api/v1/me/mcp-clients/019b0a00-0000-7000-8000-000000000001"),
    ("POST", "/api/v1/me/export-token"),
  ] {
    assert_eq!(
      call(&app, method, path, None, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }
  assert_eq!(
    call_bytes(&app, "POST", "/api/v1/me/import", None, Vec::new()).await.0,
    StatusCode::UNAUTHORIZED
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_chosen_name_replaces_the_providers_until_renamed(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.clone().router();
  let (status, profile) = call(&app, "GET", "/api/v1/me/profile", Some("ada"), None).await;
  assert_eq!(
    (status, profile),
    (StatusCode::OK, json!({ "name": "ada", "email": "ada@example.com" }))
  );
  let (status, renamed) = call(
    &app,
    "PUT",
    "/api/v1/me/profile",
    Some("ada"),
    Some(json!({ "name": "  Ada Lovelace  " })),
  )
  .await;
  assert_eq!((status, renamed["name"].clone()), (StatusCode::OK, json!("Ada Lovelace")));
  sign_in_without_model(&api, "ada").await;
  assert_eq!(
    call(&app, "GET", "/api/v1/me/profile", Some("ada"), None).await.1["name"],
    "Ada Lovelace"
  );
  for name in [json!("   "), json!("x".repeat(81))] {
    let status = call(&app, "PUT", "/api/v1/me/profile", Some("ada"), Some(json!({ "name": name })))
      .await
      .0;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{name}");
  }
  assert_eq!(
    call(&app, "GET", "/api/v1/me/profile", Some("nobody"), None).await.0,
    StatusCode::NOT_FOUND
  );
}

#[test_context(Database)]
#[tokio::test]
async fn preferences_start_at_their_defaults_and_keep_what_is_not_patched(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let (status, defaults) = call(&app, "GET", "/api/v1/me/preferences", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    defaults,
    json!({ "appearance": "system", "botAvatarSet": "organic", "sidebarDensity": "comfortable", "language": "en", "timezone": null,
      "sendWithEnter": true, "composerModelPicker": false, "streamReplies": false, "showToolActivity": false,
      "loadWebImages": false, "notificationSounds": false, "callAutoLanguage": false, "labs": [] })
  );
  let patch = json!({ "appearance": "dark", "language": "pt-BR", "timezone": "Pacific/Auckland", "loadWebImages": true });
  let (status, saved) = call(&app, "PATCH", "/api/v1/me/preferences", Some("ada"), Some(patch)).await;
  assert_eq!(status, StatusCode::OK);
  let (_, density) = call(
    &app,
    "PATCH",
    "/api/v1/me/preferences",
    Some("ada"),
    Some(json!({ "sidebarDensity": "compact" })),
  )
  .await;
  assert_eq!(
    (
      &saved["appearance"],
      &saved["language"],
      &saved["timezone"],
      &saved["loadWebImages"]
    ),
    (&json!("dark"), &json!("pt-BR"), &json!("Pacific/Auckland"), &json!(true))
  );
  assert_eq!(
    (&density["appearance"], &density["sidebarDensity"]),
    (&json!("dark"), &json!("compact"))
  );
  assert_eq!(call(&app, "GET", "/api/v1/me/preferences", Some("ada"), None).await.1, density);
  assert_eq!(
    call(&app, "GET", "/api/v1/me/preferences", Some("bob"), None).await.1,
    defaults,
    "another person's stay their own"
  );
  for (patch, why) in [
    (json!({ "timezone": "Mars/Olympus_Mons" }), "a zone that does not exist"),
    (json!({ "timezone": "+05:00" }), "a fixed offset"),
    (json!({ "language": "xx" }), "a language the app does not have"),
    (json!({ "appearance": "sepia" }), "an appearance the app does not have"),
    (json!({ "letBotsUseComputer": true }), "an unknown preference"),
  ] {
    assert_eq!(
      call(&app, "PATCH", "/api/v1/me/preferences", Some("ada"), Some(patch)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  assert_eq!(
    call(&app, "GET", "/api/v1/me/preferences", Some("nobody"), None).await.0,
    StatusCode::NOT_FOUND
  );
}

#[test_context(Database)]
#[tokio::test]
async fn labs_turn_on_and_off_one_at_a_time_in_their_order_for_their_person_only(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let toggle = |feature: &str, enabled: bool| json!({ "labToggle": { "feature": feature, "enabled": enabled } });
  let path = "/api/v1/me/preferences";

  call(&app, "PATCH", path, Some("ada"), Some(toggle("brief_updates", true))).await;
  let (status, saved) = call(&app, "PATCH", path, Some("ada"), Some(toggle("mail", true))).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    saved["labs"],
    json!(["mail", "brief_updates"]),
    "listed in Labs' order, not the order turned on"
  );
  let (_, again) = call(&app, "PATCH", path, Some("ada"), Some(toggle("mail", true))).await;
  assert_eq!(
    again["labs"],
    json!(["mail", "brief_updates"]),
    "turning one on twice lists it once"
  );
  let (_, off) = call(&app, "PATCH", path, Some("ada"), Some(toggle("brief_updates", false))).await;
  assert_eq!(off["labs"], json!(["mail"]));
  let (_, other) = call(&app, "PATCH", path, Some("ada"), Some(json!({ "loadWebImages": true }))).await;
  assert_eq!(other["labs"], json!(["mail"]), "another preference leaves the labs");
  assert_eq!(call(&app, "GET", path, Some("ada"), None).await.1["labs"], json!(["mail"]));
  assert_eq!(
    call(&app, "GET", path, Some("bob"), None).await.1["labs"],
    json!([]),
    "another person's stay their own"
  );
  assert_eq!(
    call(&app, "PATCH", path, Some("ada"), Some(toggle("payments", true))).await.0,
    StatusCode::BAD_REQUEST,
    "a feature Labs does not have"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn trusted_sites_are_each_persons_own(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let trust = |site: &str| json!({ "site": site });
  let (status, sites) = call(
    &app,
    "POST",
    "/api/v1/me/trusted-sites",
    Some("ada"),
    Some(trust(" Docs.Example.com ")),
  )
  .await;
  assert_eq!((status, sites), (StatusCode::OK, json!(["docs.example.com"])));
  call(&app, "POST", "/api/v1/me/trusted-sites", Some("ada"), Some(trust("localhost:8080"))).await;
  let (_, again) = call(
    &app,
    "POST",
    "/api/v1/me/trusted-sites",
    Some("ada"),
    Some(trust("docs.example.com")),
  )
  .await;
  assert_eq!(
    again,
    json!(["docs.example.com", "localhost:8080"]),
    "trusting a site again changes nothing"
  );
  for site in ["https://example.com/path", "a b", ""] {
    let status = call(&app, "POST", "/api/v1/me/trusted-sites", Some("ada"), Some(trust(site)))
      .await
      .0;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{site}");
  }
  assert_eq!(call(&app, "GET", "/api/v1/me/trusted-sites", Some("bob"), None).await.1, json!([]));
  let path = "/api/v1/me/trusted-sites/docs.example.com";
  assert_eq!(
    call(&app, "DELETE", path, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's site"
  );
  assert_eq!(call(&app, "DELETE", path, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "DELETE", path, Some("ada"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "GET", "/api/v1/me/trusted-sites", Some("ada"), None).await.1,
    json!(["localhost:8080"])
  );
}

#[test_context(Database)]
#[tokio::test]
async fn computer_setup_says_computers_are_off_and_whether_settings_show(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  assert_eq!(
    call(&api.clone().router(), "GET", "/api/v1/me/computers", Some("ada"), None).await,
    (
      StatusCode::OK,
      json!({ "sandboxProvider": "none", "computerSettingsEnabled": false })
    )
  );
  let app = api_with(
    database,
    test_mail(),
    Settings {
      computer_settings_enabled: true,
      ..test_settings(Admins::new(["admin@example.com"]))
    },
  )
  .await
  .router();
  assert_eq!(
    call(&app, "GET", "/api/v1/me/computers", Some("ada"), None).await.1,
    json!({ "sandboxProvider": "none", "computerSettingsEnabled": true })
  );
  assert_eq!(
    call(&app, "GET", "/api/v1/me/computers", None, None).await.0,
    StatusCode::UNAUTHORIZED
  );
}

#[test_context(Database)]
#[tokio::test]
async fn paired_devices_are_each_persons_own_and_limited_per_kind(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let pair = |name: &str, platform: &str| json!({ "name": name, "platform": platform });
  let (status, laptop) = call(&app, "POST", "/api/v1/me/devices", Some("ada"), Some(pair("Ada's Mac", "darwin"))).await;
  assert_eq!(status, StatusCode::CREATED);
  assert!(!laptop["token"].as_str().unwrap().is_empty(), "the token is answered once");
  let (_, phone) = call(&app, "POST", "/api/v1/me/devices", Some("ada"), Some(pair("Pixel", "android"))).await;
  for (body, why) in [
    (pair("", "linux"), "a blank name"),
    (pair(&"x".repeat(129), "linux"), "a long name"),
    (pair("Box", "ios"), "an unknown platform"),
    (json!({ "name": "Box", "platform": "linux", "pairingKey": "a" }), "an unknown field"),
  ] {
    assert_eq!(
      call(&app, "POST", "/api/v1/me/devices", Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  let (status, list) = call(&app, "GET", "/api/v1/me/devices", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    list,
    json!({
      "devices": [{ "deviceId": laptop["deviceId"], "name": "Ada's Mac", "platform": "darwin", "connected": false, "bound": false }],
      "phones": [{ "deviceId": phone["deviceId"], "name": "Pixel" }],
    })
  );
  assert_eq!(
    call(&app, "GET", "/api/v1/me/devices", Some("bob"), None).await.1,
    json!({ "devices": [], "phones": [] })
  );

  for index in 1..10 {
    let status = call(
      &app,
      "POST",
      "/api/v1/me/devices",
      Some("ada"),
      Some(pair(&format!("Mac {index}"), "linux")),
    )
    .await
    .0;
    assert_eq!(status, StatusCode::CREATED, "computer {index}");
  }
  assert_eq!(
    call(&app, "POST", "/api/v1/me/devices", Some("ada"), Some(pair("One more", "win32"))).await,
    (StatusCode::CONFLICT, Value::Null),
    "an eleventh computer"
  );
  assert_eq!(
    call(
      &app,
      "POST",
      "/api/v1/me/devices",
      Some("ada"),
      Some(pair("Second phone", "android"))
    )
    .await
    .0,
    StatusCode::CREATED,
    "phones count apart from computers"
  );

  let path = format!("/api/v1/me/devices/{}", laptop["deviceId"].as_str().unwrap());
  assert_eq!(
    call(&app, "DELETE", &path, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's device"
  );
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "DELETE", "/api/v1/me/devices/not-an-id", Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "POST", "/api/v1/me/devices", Some("ada"), Some(pair("Replacement", "darwin")))
      .await
      .0,
    StatusCode::CREATED,
    "a removed computer frees its place"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn an_api_key_shows_once_and_only_its_owner_revokes_it(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let (status, created) = call(
    &app,
    "POST",
    "/api/v1/me/api-keys",
    Some("ada"),
    Some(json!({ "name": " Deploy script " })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);
  let key = created["key"].as_str().unwrap();
  assert!(key.starts_with("pdz_") && key.len() > 40, "{key}");
  assert!(key.starts_with(created["start"].as_str().unwrap()));
  assert_eq!((&created["name"], &created["lastUsedAt"]), (&json!("Deploy script"), &Value::Null));
  let (_, listed) = call(&app, "GET", "/api/v1/me/api-keys", Some("ada"), None).await;
  let mut expected = created.clone();
  expected.as_object_mut().unwrap().remove("key");
  assert_eq!(listed, json!([expected]), "the list never holds the key");
  let stored: Vec<u8> = database
    .pool
    .get()
    .await
    .unwrap()
    .query_one("SELECT key_hash FROM api_keys", &[])
    .await
    .unwrap()
    .get(0);
  assert_ne!(stored, key.as_bytes(), "only a hash is stored");
  for name in [json!(""), json!("k".repeat(65))] {
    let status = call(&app, "POST", "/api/v1/me/api-keys", Some("ada"), Some(json!({ "name": name })))
      .await
      .0;
    assert_eq!(status, StatusCode::BAD_REQUEST);
  }
  assert_eq!(call(&app, "GET", "/api/v1/me/api-keys", Some("bob"), None).await.1, json!([]));
  let path = format!("/api/v1/me/api-keys/{}", created["id"].as_str().unwrap());
  assert_eq!(
    call(&app, "DELETE", &path, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's key"
  );
  assert_eq!(
    call(&app, "DELETE", "/api/v1/me/api-keys/not-a-key", Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "GET", "/api/v1/me/api-keys", Some("ada"), None).await.1, json!([]));
}

#[test_context(Database)]
#[tokio::test]
async fn an_mcp_client_is_disconnected_only_by_the_person_it_acts_for(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let client = Uuid::now_v7();
  database
    .pool
    .get()
    .await
    .unwrap()
    .execute(
      "INSERT INTO mcp_clients (id, user_id, label) SELECT $1, id, 'Claude Desktop' FROM users WHERE subject = 'ada'",
      &[&client],
    )
    .await
    .unwrap();
  let (status, clients) = call(&app, "GET", "/api/v1/me/mcp-clients", Some("ada"), None).await;
  assert_eq!(
    (status, clients),
    (StatusCode::OK, json!([{ "id": client.to_string(), "label": "Claude Desktop" }]))
  );
  assert_eq!(call(&app, "GET", "/api/v1/me/mcp-clients", Some("bob"), None).await.1, json!([]));
  let path = format!("/api/v1/me/mcp-clients/{client}");
  assert_eq!(
    call(&app, "DELETE", &path, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's client"
  );
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(call(&app, "GET", "/api/v1/me/mcp-clients", Some("ada"), None).await.1, json!([]));
}

#[test_context(Database)]
#[tokio::test]
async fn an_export_imports_into_new_spaces_with_its_bots_and_messages(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let (_, chats) = call(&app, "GET", "/api/v1/chats", Some("ada"), None).await;
  let chat = chats[0]["id"].as_str().unwrap().to_owned();
  let message = json!({ "id": Uuid::now_v7().to_string(), "blocks": [{ "kind": "text", "text": "Remember the lighthouse" }] });
  let status = call(&app, "POST", &format!("/api/v1/chats/{chat}/messages"), Some("ada"), Some(message))
    .await
    .0;
  assert!(status.is_success(), "{status}");

  let (status, token) = call(&app, "POST", "/api/v1/me/export-token", Some("ada"), None).await;
  assert_eq!(status, StatusCode::CREATED);
  let download = format!("/api/v1/me/export?token={}", token["token"].as_str().unwrap());
  let (status, archive) = call_bytes(&app, "GET", &download, None, Vec::new()).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    call_bytes(&app, "GET", &download, None, Vec::new()).await.0,
    StatusCode::NOT_FOUND,
    "a token works once"
  );
  assert_eq!(
    call_bytes(&app, "GET", "/api/v1/me/export?token=made-up", None, Vec::new()).await.0,
    StatusCode::NOT_FOUND
  );

  let (status, imported) = call_bytes(&app, "POST", "/api/v1/me/import", Some("bob"), archive).await;
  assert_eq!(status, StatusCode::CREATED);
  let imported: Value = serde_json::from_slice(&imported).unwrap();
  assert_eq!(imported["spaces"][0]["name"], "Personal");
  let space = imported["spaces"][0]["id"].as_str().unwrap();
  let (_, bob_chats) = call(&app, "GET", "/api/v1/chats", Some("bob"), None).await;
  let restored = bob_chats
    .as_array()
    .unwrap()
    .iter()
    .find(|chat| chat["spaceId"] == space)
    .expect("the imported space's chat");
  assert_eq!(restored["title"], "Assistant");
  assert_ne!(restored["id"], chat, "an import gives new identifiers");
  let (_, page) = call(
    &app,
    "GET",
    &format!("/api/v1/chats/{}/messages", restored["id"].as_str().unwrap()),
    Some("bob"),
    None,
  )
  .await;
  let words: Vec<&Value> = page["messages"]
    .as_array()
    .unwrap()
    .iter()
    .map(|message| &message["blocks"][0]["text"])
    .collect();
  assert_eq!(words, [&json!("Remember the lighthouse")]);
  assert_eq!(page["messages"][0]["mine"], true, "a person's message becomes the importer's");

  for (body, why) in [(b"not a zip".to_vec(), "bytes that are not a zip"), (Vec::new(), "an empty body")] {
    assert_eq!(
      call_bytes(&app, "POST", "/api/v1/me/import", Some("bob"), body).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
}

#[test_context(Database)]
#[tokio::test]
async fn approval_routes_need_a_bearer_token(database: &mut Database) {
  let app = api(database).await.router();
  let space = "019b0a00-0000-7000-8000-000000000001";
  for (method, path) in [
    ("GET", "/api/v1/approvals/tools".to_owned()),
    ("GET", "/api/v1/me/approvals/mode".to_owned()),
    ("PUT", "/api/v1/me/approvals/mode".to_owned()),
    ("GET", "/api/v1/me/approvals/rules".to_owned()),
    ("PUT", "/api/v1/me/approvals/rules".to_owned()),
    ("DELETE", format!("/api/v1/me/approvals/rules/{space}")),
    ("GET", format!("/api/v1/spaces/{space}/approvals")),
    ("PUT", format!("/api/v1/spaces/{space}/approvals")),
    ("GET", format!("/api/v1/spaces/{space}/approvals/mode")),
    ("PUT", format!("/api/v1/spaces/{space}/approvals/mode")),
    ("GET", format!("/api/v1/spaces/{space}/approvals/rules")),
    ("PUT", format!("/api/v1/spaces/{space}/approvals/rules")),
    ("DELETE", format!("/api/v1/spaces/{space}/approvals/rules/{space}")),
    ("GET", "/api/v1/me/spending-limit".to_owned()),
    ("PUT", "/api/v1/me/spending-limit".to_owned()),
    ("GET", "/api/v1/me/spending-limit/payments".to_owned()),
  ] {
    assert_eq!(
      call(&app, method, &path, None, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }
}

#[test_context(Database)]
#[tokio::test]
async fn the_approval_mode_starts_at_auto_and_offers_auto_once_an_approval_model_is_set(database: &mut Database) {
  let api = api(database).await;
  sign_in(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.clone().router();
  let mode = "/api/v1/me/approvals/mode";
  let (status, start) = call(&app, "GET", mode, Some("ada"), None).await;
  assert_eq!(
    (status, start),
    (StatusCode::OK, json!({ "mode": "auto", "checkerAvailable": false }))
  );
  let (status, saved) = call(&app, "PUT", mode, Some("ada"), Some(json!({ "mode": "never" }))).await;
  assert_eq!(
    (status, saved),
    (StatusCode::OK, json!({ "mode": "never", "checkerAvailable": false }))
  );
  assert_eq!(call(&app, "GET", mode, Some("ada"), None).await.1["mode"], "never");
  assert_eq!(
    call(&app, "GET", mode, Some("bob"), None).await.1["mode"],
    "auto",
    "another person's mode stays their own"
  );
  for body in [json!({ "mode": "sometimes" }), json!({ "mode": "ask", "enabled": true }), json!({})] {
    assert_eq!(
      call(&app, "PUT", mode, Some("ada"), Some(body.clone())).await.0,
      StatusCode::BAD_REQUEST,
      "{body}"
    );
  }
  assert_eq!(call(&app, "GET", mode, Some("nobody"), None).await.0, StatusCode::NOT_FOUND);

  let identity = Identity::from(AccessClaims {
    iss: "issuer".into(),
    sub: "ada".into(),
  });
  let approval = ModelRolePatch {
    primary: Some(Some(ModelChoicePatch {
      provider: "openai-compatible".into(),
      model_id: "model-a".into(),
      credential_id: Some("019b0a00-0000-7000-8000-000000000301".into()),
      thinking_level: None,
    })),
    ..ModelRolePatch::default()
  };
  api
    .engine
    .credentials
    .save_role(&identity, ModelRole::Approval, &approval, None)
    .await
    .unwrap();
  assert_eq!(
    call(&app, "GET", mode, Some("ada"), None).await.1["checkerAvailable"],
    true,
    "an approval model lets Auto judge"
  );
  let (_, tools) = call(&app, "GET", "/api/v1/approvals/tools", Some("ada"), None).await;
  let tools = tools.as_array().unwrap();
  assert!(tools.contains(&json!("send_email")) && tools.contains(&json!("claim_email_address")));
}

#[test_context(Database)]
#[tokio::test]
async fn approval_rules_keep_one_rule_per_match_and_only_their_owner_removes_them(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let rules = "/api/v1/me/approvals/rules";
  let rule = |effect: &str, kind: &str, value: &str| json!({ "effect": effect, "matchKind": kind, "matchValue": value });
  let (status, asked) = call(
    &app,
    "PUT",
    rules,
    Some("ada"),
    Some(rule("require_approval", "tool", " send_email ")),
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (&asked["matchValue"], &asked["effects"]),
    (&json!("send_email"), &json!(["always_allow", "require_approval", "deny"]))
  );
  let (_, blocked) = call(&app, "PUT", rules, Some("ada"), Some(rule("deny", "tool", "SEND_EMAIL"))).await;
  assert_ne!(blocked["id"], asked["id"], "another effect on the same tool is a new rule");
  let (_, again) = call(&app, "PUT", rules, Some("ada"), Some(rule("deny", "tool", "SEND_EMAIL"))).await;
  assert_eq!(again, blocked, "saving the same rule changes nothing");
  let (_, explicit) = call(
    &app,
    "PUT",
    rules,
    Some("ada"),
    Some(rule("require_approval", "tool", "set_child_instructions")),
  )
  .await;
  assert_eq!(explicit["effects"], json!(["require_approval", "deny"]));
  let (status, listed) = call(&app, "GET", rules, Some("ada"), None).await;
  assert_eq!((status, listed), (StatusCode::OK, json!([blocked, explicit])));
  for (body, why) in [
    (
      rule("always_allow", "tool", "claim_email_address"),
      "a tool a person approves every time",
    ),
    (
      rule("deny", "connection_tool", "connection-tool:{}"),
      "a connection action without its connection",
    ),
    (rule("deny", "category", "email"), "an older category"),
    (rule("deny", "site", "   "), "a blank value"),
  ] {
    assert_eq!(
      call(&app, "PUT", rules, Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  assert_eq!(call(&app, "GET", rules, Some("bob"), None).await.1, json!([]));
  let path = format!("{rules}/{}", blocked["id"].as_str().unwrap());
  assert_eq!(
    call(&app, "DELETE", &path, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's rule"
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{rules}/not-a-rule"), Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "DELETE", &path, Some("ada"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(call(&app, "GET", rules, Some("ada"), None).await.1, json!([explicit]));
}

#[test_context(Database)]
#[tokio::test]
async fn a_space_uses_its_own_approvals_from_the_accounts_only_while_it_overrides_them(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let site = json!({ "effect": "always_allow", "matchKind": "site", "matchValue": "example.com" });
  let (_, account_rule) = call(&app, "PUT", "/api/v1/me/approvals/rules", Some("ada"), Some(site)).await;
  call(
    &app,
    "PUT",
    "/api/v1/me/approvals/mode",
    Some("ada"),
    Some(json!({ "mode": "ask" })),
  )
  .await;
  let overrides = format!("/api/v1/spaces/{space}/approvals");
  let rules = format!("{overrides}/rules");
  let mode = format!("{overrides}/mode");
  assert_eq!(
    call(&app, "GET", &overrides, Some("ada"), None).await.1,
    json!({ "overridden": false })
  );
  assert_eq!(call(&app, "GET", &rules, Some("ada"), None).await.1, json!([]));
  assert_eq!(
    call(&app, "PUT", &overrides, Some("ada"), Some(json!({ "overridden": true })))
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, "GET", &overrides, Some("ada"), None).await.1,
    json!({ "overridden": true })
  );
  let (_, copied) = call(&app, "GET", &rules, Some("ada"), None).await;
  assert_eq!(copied[0]["matchValue"], "example.com", "the space starts from the account's rules");
  assert_ne!(copied[0]["id"], account_rule["id"]);
  assert_eq!(call(&app, "GET", &mode, Some("ada"), None).await.1["mode"], "ask");

  let blocked = json!({ "effect": "deny", "matchKind": "site", "matchValue": "Example.com" });
  let (status, space_rule) = call(&app, "PUT", &rules, Some("ada"), Some(blocked.clone())).await;
  assert_eq!(status, StatusCode::OK);
  call(&app, "PUT", &mode, Some("ada"), Some(json!({ "mode": "never" }))).await;
  assert_eq!(
    call(&app, "GET", "/api/v1/me/approvals/rules", Some("ada"), None).await.1,
    json!([account_rule]),
    "the account's rules stay as they were"
  );
  assert_eq!(
    call(&app, "GET", "/api/v1/me/approvals/mode", Some("ada"), None).await.1["mode"],
    "ask"
  );

  for (method, path, body) in [
    ("GET", overrides.clone(), None),
    ("PUT", overrides.clone(), Some(json!({ "overridden": false }))),
    ("GET", rules.clone(), None),
    ("PUT", rules.clone(), Some(blocked)),
    ("DELETE", format!("{rules}/{}", space_rule["id"].as_str().unwrap()), None),
    ("GET", mode.clone(), None),
    ("PUT", mode.clone(), Some(json!({ "mode": "ask" }))),
  ] {
    assert_eq!(
      call(&app, method, &path, Some("bob"), body).await.0,
      StatusCode::NOT_FOUND,
      "{method} {path} by someone outside the space"
    );
  }

  assert_eq!(
    call(&app, "PUT", &overrides, Some("ada"), Some(json!({ "overridden": false })))
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, "GET", &rules, Some("ada"), None).await.1,
    json!([]),
    "following the account again forgets the space's own"
  );
  assert_eq!(call(&app, "GET", &mode, Some("ada"), None).await.1["mode"], "auto");
}

#[test_context(Database)]
#[tokio::test]
async fn the_spending_limit_shows_once_set_or_paid_and_counts_its_periods_payments(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let limit = "/api/v1/me/spending-limit";
  let payments = "/api/v1/me/spending-limit/payments";
  let (status, start) = call(&app, "GET", limit, Some("ada"), None).await;
  assert_eq!(
    (status, start),
    (StatusCode::OK, json!({ "limit": null, "spent": 0, "shown": false }))
  );
  assert_eq!(call(&app, "GET", payments, Some("ada"), None).await.1, json!([]));

  let total = json!({ "limit": { "amount": 5000, "currency": "usd", "period": "none" } });
  let (status, set) = call(&app, "PUT", limit, Some("ada"), Some(total.clone())).await;
  assert_eq!(
    (status, set),
    (StatusCode::OK, json!({ "limit": total["limit"], "spent": 0, "shown": true }))
  );

  let client = database.pool.get().await.unwrap();
  let bot: Uuid = client
    .query_one("SELECT id FROM bots WHERE space_id = $1", &[&Uuid::parse_str(&space).unwrap()])
    .await
    .unwrap()
    .get(0);
  let pay = |amount: i64, currency: &'static str, released: bool, bot: Uuid| {
    let client = &client;
    async move {
      let id = Uuid::now_v7();
      client
        .execute(
          "INSERT INTO payments (id, user_id, bot_id, site, amount, currency, released_at)
           SELECT $1, id, $2, 'shop.example.com', $3, $4, CASE WHEN $5 THEN now() END FROM users WHERE subject = 'ada'",
          &[&id, &bot, &amount, &currency, &released],
        )
        .await
        .unwrap();
      id
    }
  };
  let counted = pay(1500, "usd", false, bot).await;
  pay(900, "usd", true, bot).await;
  pay(700, "eur", false, bot).await;
  let gone = pay(300, "usd", false, Uuid::now_v7()).await;
  assert_eq!(
    call(&app, "GET", limit, Some("ada"), None).await.1["spent"],
    1800,
    "only counted payments in the limit's currency since it was set"
  );
  let (_, listed) = call(&app, "GET", payments, Some("ada"), None).await;
  let listed: Vec<(&Value, &Value)> = listed
    .as_array()
    .unwrap()
    .iter()
    .map(|payment| (&payment["id"], &payment["botName"]))
    .collect();
  assert_eq!(listed.len(), 3, "a released payment is not listed");
  assert_eq!(
    listed[0],
    (&json!(gone.to_string()), &Value::Null),
    "newest first; a bot that is gone has no name"
  );
  assert_eq!(listed[2], (&json!(counted.to_string()), &json!("Assistant")));

  let monthly = json!({ "limit": { "amount": 5000, "currency": "usd", "period": "month" } });
  call(&app, "PUT", limit, Some("ada"), Some(monthly)).await;
  let (_, restarted) = call(&app, "PUT", limit, Some("ada"), Some(total)).await;
  assert_eq!(restarted["spent"], 0, "a limit switched to never resetting counts from then");

  for (body, why) in [
    (
      json!({ "limit": { "amount": 0, "currency": "usd", "period": "day" } }),
      "nothing to spend",
    ),
    (
      json!({ "limit": { "amount": 100_000_001, "currency": "usd", "period": "day" } }),
      "over the largest limit",
    ),
    (
      json!({ "limit": { "amount": 100, "currency": "jpy", "period": "day" } }),
      "an unknown currency",
    ),
    (
      json!({ "limit": { "amount": 100, "currency": "usd", "period": "year" } }),
      "an unknown period",
    ),
  ] {
    assert_eq!(
      call(&app, "PUT", limit, Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  let (_, removed) = call(&app, "PUT", limit, Some("ada"), Some(json!({ "limit": null }))).await;
  assert_eq!(
    removed,
    json!({ "limit": null, "spent": 0, "shown": true }),
    "a bot that paid keeps the setting shown"
  );
  assert_eq!(
    call(&app, "GET", limit, Some("bob"), None).await.1,
    json!({ "limit": null, "spent": 0, "shown": false }),
    "another person's spending is their own"
  );
  assert_eq!(call(&app, "GET", payments, Some("bob"), None).await.1, json!([]));
  assert_eq!(call(&app, "GET", limit, Some("nobody"), None).await.0, StatusCode::NOT_FOUND);
}

#[test_context(Database)]
#[tokio::test]
async fn vault_routes_need_a_bearer_token(database: &mut Database) {
  let app = api(database).await.router();
  let space = "019b0a00-0000-7000-8000-000000000001";
  for (method, path) in [
    ("GET", "/api/v1/me/vault/items".to_owned()),
    ("PUT", "/api/v1/me/vault/items".to_owned()),
    ("DELETE", "/api/v1/me/vault/items/home".to_owned()),
    ("POST", "/api/v1/me/vault/items/home/reveal".to_owned()),
    ("POST", "/api/v1/me/vault/import".to_owned()),
    ("GET", format!("/api/v1/spaces/{space}/vault")),
    ("PUT", format!("/api/v1/spaces/{space}/vault")),
    ("GET", format!("/api/v1/spaces/{space}/vault/items")),
    ("PUT", format!("/api/v1/spaces/{space}/vault/items")),
    ("DELETE", format!("/api/v1/spaces/{space}/vault/items/home")),
    ("POST", format!("/api/v1/spaces/{space}/vault/items/home/reveal")),
    ("POST", format!("/api/v1/spaces/{space}/vault/import")),
  ] {
    assert_eq!(
      call(&app, method, &path, None, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }
}

fn login(origin: &str, username: &str, password: &str) -> Value {
  json!({
    "destination": { "origin": origin, "auth": { "type": "login" } },
    "value": { "fields": [
      { "label": "Username", "value": username, "hidden": false },
      { "label": "Password", "value": password, "hidden": true },
    ] },
  })
}

#[test_context(Database)]
#[tokio::test]
async fn vault_items_are_sealed_named_from_their_title_and_only_their_owner_reaches_them(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let items = "/api/v1/me/vault/items";

  let mut first = login("https://www.example.com/login?next=1", " ada@example.com ", "hunter2-secret");
  first["value"]["otp"] = json!("JBSWY3DPEHPK3PXP");
  let (status, saved) = call(&app, "PUT", items, Some("ada"), Some(first)).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (
      &saved["name"],
      &saved["origin"],
      &saved["title"],
      &saved["policy"],
      &saved["allBots"]
    ),
    (
      &json!("example-com"),
      &json!("https://www.example.com"),
      &json!("example.com"),
      &json!("allow"),
      &json!(true)
    ),
    "a pasted page is saved under its site and named from the site it shows"
  );
  assert_eq!(saved["preview"], json!({ "username": "ada@example.com", "otp": true }));
  let (_, second) = call(&app, "PUT", items, Some("ada"), Some(login("https://example.com", "ada", "pw"))).await;
  assert_eq!(
    second["name"], "example-com-2",
    "a second item of the same title takes the next free name"
  );

  let client = database.pool.get().await.unwrap();
  for row in client.query("SELECT value FROM vault_items", &[]).await.unwrap() {
    let sealed: Vec<u8> = row.get(0);
    assert!(
      !sealed.windows(14).any(|window| window == b"hunter2-secret"),
      "values are stored sealed"
    );
  }

  let reveal = format!("{items}/example-com/reveal");
  let (status, revealed) = call(&app, "POST", &reveal, Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(revealed["fields"][1]["value"], "hunter2-secret");
  assert_eq!(revealed["otp"], "JBSWY3DPEHPK3PXP");

  let mut changed = login("https://www.example.com", "ada@example.com", "new-password");
  changed["destination"]["name"] = json!("example-com");
  call(&app, "PUT", items, Some("ada"), Some(changed)).await;
  assert_eq!(call(&app, "POST", &reveal, Some("ada"), None).await.1["otp"], "JBSWY3DPEHPK3PXP");
  let relabel = json!({
    "destination": { "name": "example-com", "origin": "https://www.example.com", "auth": { "type": "login" } },
    "title": " Work ", "note": "For travel", "policy": "ask", "alsoOn": ["https://shop.example.com/cart", "https://www.example.com"],
  });
  let (status, relabelled) = call(&app, "PUT", items, Some("ada"), Some(relabel)).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (
      &relabelled["title"],
      &relabelled["note"],
      &relabelled["policy"],
      &relabelled["alsoOn"]
    ),
    (
      &json!("Work"),
      &json!("For travel"),
      &json!("ask"),
      &json!(["https://shop.example.com"])
    )
  );
  assert_eq!(
    call(&app, "POST", &reveal, Some("ada"), None).await.1["fields"][1]["value"],
    "new-password"
  );

  let (status, listed) = call(&app, "GET", items, Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    listed
      .as_array()
      .unwrap()
      .iter()
      .map(|item| item["name"].clone())
      .collect::<Vec<_>>(),
    vec![json!("example-com"), json!("example-com-2")]
  );

  assert_eq!(call(&app, "GET", items, Some("bob"), None).await.1, json!([]));
  assert_eq!(call(&app, "POST", &reveal, Some("bob"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "DELETE", &format!("{items}/example-com"), Some("bob"), None).await.0,
    StatusCode::NOT_FOUND
  );
  let mut bobs = login("https://www.example.com", "bob", "x");
  bobs["destination"]["name"] = json!("example-com");
  bobs.as_object_mut().unwrap().remove("value");
  bobs["title"] = json!("Taken");
  assert_eq!(
    call(&app, "PUT", items, Some("bob"), Some(bobs)).await.0,
    StatusCode::NOT_FOUND,
    "another person's item can't be relabelled"
  );
  assert_eq!(call(&app, "GET", items, Some("nobody"), None).await.0, StatusCode::NOT_FOUND);

  assert_eq!(
    call(&app, "DELETE", &format!("{items}/example-com-2"), Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{items}/example-com-2"), Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
}

#[test_context(Database)]
#[tokio::test]
async fn vault_saves_refuse_values_and_uses_their_kind_does_not_allow(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.router();
  let items = "/api/v1/me/vault/items";
  let card = json!({
    "destination": { "auth": { "type": "card" } },
    "value": { "card": { "number": "4242 4242 4242 4242", "expMonth": 8, "expYear": 2030, "cvc": " 123 " } },
  });
  let (status, saved) = call(&app, "PUT", items, Some("ada"), Some(card)).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!((&saved["name"], &saved["title"]), (&json!("visa-4242"), &json!("Visa ·· 4242")));
  assert_eq!(
    saved["preview"]["card"],
    json!({ "brand": "Visa", "last4": "4242", "expMonth": 8, "expYear": 2030 })
  );
  let contact = json!({ "destination": { "auth": { "type": "contact" } }, "value": { "contact": { "name": " Ada Lovelace " } } });
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(contact)).await.1["title"],
    "Ada Lovelace"
  );
  let variable = |name: &str| json!({ "destination": { "name": name, "auth": { "type": "command" } }, "value": { "value": "v" } });
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(variable("deploy-key"))).await.0,
    StatusCode::OK
  );
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(variable("deploy_key"))).await.0,
    StatusCode::BAD_REQUEST,
    "another item already exports $DEPLOY_KEY"
  );
  let mut moved = json!({
    "destination": { "name": "visa-4242", "origin": "https://example.com", "auth": { "type": "bearer" } },
    "value": { "value": "k" },
  });
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(moved.clone())).await.0,
    StatusCode::BAD_REQUEST,
    "a saved item never changes its destination"
  );
  moved["destination"] = json!({ "name": "visa-4242", "auth": { "type": "card" } });
  moved.as_object_mut().unwrap().remove("value");
  moved["policy"] = json!("ask");
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(moved)).await.0,
    StatusCode::BAD_REQUEST,
    "only a login asks first"
  );
  for (body, why) in [
    (login("http://example.com", "a", "b"), "a login on plain HTTP"),
    (login("https://169.254.169.254", "a", "b"), "a cloud metadata service"),
    (
      json!({ "destination": { "auth": { "type": "card" } }, "value": { "card": { "number": "4242424242424241", "expMonth": 8, "expYear": 2030 } } }),
      "a number that fails its check",
    ),
    (
      json!({ "destination": { "auth": { "type": "command" } } }),
      "a new item without its value",
    ),
    (
      json!({ "destination": { "origin": "https://example.com", "auth": { "type": "bearer" } }, "value": { "value": "k\n" } }),
      "a key that can't be a header",
    ),
    (
      json!({ "destination": { "auth": { "type": "contact" } }, "value": { "contact": { "name": "A" } }, "policy": "off" }),
      "a contact isn't secret",
    ),
    (
      json!({ "destination": { "name": "path", "auth": { "type": "command" } }, "value": { "value": "v" } }),
      "a reserved variable",
    ),
  ] {
    assert_eq!(
      call(&app, "PUT", items, Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
}

#[test_context(Database)]
#[tokio::test]
async fn vault_items_are_limited_only_to_their_owners_bots(database: &mut Database) {
  let api = api(database).await;
  let ada_space = sign_in_without_model(&api, "ada").await;
  let bob_space = sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let client = database.pool.get().await.unwrap();
  let bot_of = async |space: &str| -> String {
    let row = client
      .query_one("SELECT id FROM bots WHERE space_id = $1", &[&Uuid::parse_str(space).unwrap()])
      .await
      .unwrap();
    row.get::<_, Uuid>(0).to_string()
  };
  let ada_bot = bot_of(&ada_space).await;
  let bob_bot = bot_of(&bob_space).await;
  let items = "/api/v1/me/vault/items";
  let mut limited = login("https://example.com", "ada", "pw");
  limited["allBots"] = json!(false);
  limited["botIds"] = json!([ada_bot]);
  let (status, saved) = call(&app, "PUT", items, Some("ada"), Some(limited.clone())).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!((&saved["allBots"], &saved["botIds"]), (&json!(false), &json!([ada_bot])));
  limited["botIds"] = json!([bob_bot]);
  assert_eq!(
    call(&app, "PUT", items, Some("ada"), Some(limited)).await.0,
    StatusCode::NOT_FOUND,
    "another person's bot"
  );
  let every = json!({
    "destination": { "name": "example-com", "origin": "https://example.com", "auth": { "type": "login" } }, "allBots": true,
  });
  let (_, opened) = call(&app, "PUT", items, Some("ada"), Some(every)).await;
  assert_eq!((&opened["allBots"], &opened["botIds"]), (&json!(true), &json!([])));
}

#[test_context(Database)]
#[tokio::test]
async fn a_vault_import_saves_new_https_logins_and_counts_the_rest(database: &mut Database) {
  let api = api(database).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.router();
  call(
    &app,
    "PUT",
    "/api/v1/me/vault/items",
    Some("ada"),
    Some(login("https://example.com", "ada", "pw")),
  )
  .await;
  let row = |title: &str, origin: &str, username: &str, password: &str| json!({ "title": title, "origin": origin, "username": username, "password": password });
  let (status, result) = call(
    &app,
    "POST",
    "/api/v1/me/vault/import",
    Some("ada"),
    Some(json!({ "rows": [
      row("Shop", "shop.example.com", "ada", "s3cret"),
      row("", "http://plain.example", "ada", "x"),
      row("Empty", "https://empty.example", "ada", ""),
      row("Again", "https://example.com/login", " ada ", "other"),
    ] })),
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    result,
    json!({
      "added": 1,
      "skipped": { "notHttps": 1, "noPassword": 1, "duplicate": 1, "invalid": 0, "limit": 0 },
      "notSaved": [
        { "index": 1, "reason": "notHttps" },
        { "index": 2, "reason": "noPassword" },
        { "index": 3, "reason": "duplicate" },
      ],
    })
  );
  let (_, listed) = call(&app, "GET", "/api/v1/me/vault/items", Some("ada"), None).await;
  let shop = listed.as_array().unwrap().iter().find(|item| item["name"] == "shop").unwrap();
  assert_eq!(
    (&shop["origin"], &shop["title"], &shop["preview"]["username"]),
    (&json!("https://shop.example.com"), &json!("Shop"), &json!("ada"))
  );
  assert_eq!(
    call(&app, "POST", "/api/v1/me/vault/import", Some("ada"), Some(json!({ "rows": [] })))
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_space_keeps_its_own_vault_only_while_it_overrides_the_accounts(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  let bobs = sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let overrides = format!("/api/v1/spaces/{space}/vault");
  let items = format!("{overrides}/items");
  assert_eq!(
    call(&app, "GET", &overrides, Some("ada"), None).await.1,
    json!({ "overridden": false })
  );
  assert_eq!(
    call(&app, "PUT", &items, Some("ada"), Some(login("https://example.com", "ada", "pw")))
      .await
      .0,
    StatusCode::CONFLICT,
    "a space that uses the account's vault takes no items of its own"
  );
  assert_eq!(
    call(&app, "PUT", &overrides, Some("ada"), Some(json!({ "overridden": true })))
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  let (status, saved) = call(&app, "PUT", &items, Some("ada"), Some(login("https://example.com", "ada", "pw"))).await;
  assert_eq!(status, StatusCode::OK);
  let reveal = format!("{items}/{}/reveal", saved["name"].as_str().unwrap());
  assert_eq!(call(&app, "POST", &reveal, Some("ada"), None).await.1["fields"][1]["value"], "pw");
  assert_eq!(call(&app, "GET", "/api/v1/me/vault/items", Some("ada"), None).await.1, json!([]));

  for (method, path) in [
    ("GET", overrides.clone()),
    ("GET", items.clone()),
    ("POST", reveal.clone()),
    ("DELETE", format!("{items}/example-com")),
  ] {
    assert_eq!(
      call(&app, method, &path, Some("bob"), None).await.0,
      StatusCode::NOT_FOUND,
      "{method} {path} in another person's space"
    );
  }
  assert_eq!(
    call(
      &app,
      "PUT",
      &format!("/api/v1/spaces/{bobs}/vault"),
      Some("ada"),
      Some(json!({ "overridden": true }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );

  call(&app, "PUT", &overrides, Some("ada"), Some(json!({ "overridden": false }))).await;
  assert_eq!(
    call(&app, "GET", &items, Some("ada"), None).await.1,
    json!([]),
    "using the account's vault again forgets the space's own items"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn memory_routes_need_a_bearer_token(database: &mut Database) {
  let app = api(database).await.router();
  let space = "019b0a00-0000-7000-8000-000000000001";
  let document = "019b0a00-0000-7000-8000-000000000002";
  for (method, path) in [
    ("GET", "/api/v1/memory/providers".to_owned()),
    ("GET", "/api/v1/me/memory/provider".to_owned()),
    ("PUT", "/api/v1/me/memory/provider".to_owned()),
    ("PATCH", "/api/v1/me/memory/provider".to_owned()),
    ("DELETE", "/api/v1/me/memory/provider".to_owned()),
    ("PUT", "/api/v1/me/memory/provider/scope".to_owned()),
    ("GET", format!("/api/v1/spaces/{space}/memory/provider")),
    ("GET", format!("/api/v1/spaces/{space}/memory")),
    ("PUT", format!("/api/v1/spaces/{space}/memory/{document}")),
    ("DELETE", format!("/api/v1/spaces/{space}/memory/{document}")),
    ("POST", format!("/api/v1/spaces/{space}/memory/{document}/download-token")),
  ] {
    assert_eq!(
      call(&app, method, &path, None, None).await.0,
      StatusCode::UNAUTHORIZED,
      "{method} {path}"
    );
  }
}

async fn fetch_text(app: &Router, path: &str) -> (StatusCode, String) {
  let response = app
    .clone()
    .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
    .await
    .unwrap();
  let status = response.status();
  let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
  (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[test_context(Database)]
#[tokio::test]
async fn shared_memory_is_sealed_saved_from_its_revision_and_only_its_space_reaches_it(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let client = database.pool.get().await.unwrap();
  let bot: Uuid = client
    .query_one("SELECT id FROM bots WHERE space_id = $1::text::uuid", &[&space])
    .await
    .unwrap()
    .get(0);
  let bot = bot.to_string();
  let documents: Vec<RememberedDocument> = serde_json::from_value(json!([
    { "bot": bot, "path": "MEMORY.md", "content": "# Memory\n\nShips on Fridays.\n" },
    { "bot": bot, "path": "ARCHIVE.md", "content": "Retired project\n" },
  ]))
  .unwrap();
  api.engine.import_memory(&documents).await.unwrap();
  let app = api.router();
  let memory = format!("/api/v1/spaces/{space}/memory");

  for row in client.query("SELECT content FROM memory_documents", &[]).await.unwrap() {
    let sealed: Vec<u8> = row.get(0);
    assert!(!sealed.windows(7).any(|window| window == b"Fridays"), "documents are stored sealed");
  }

  let (status, listed) = call(&app, "GET", &memory, Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  let paths: Vec<_> = listed.as_array().unwrap().iter().map(|doc| doc["path"].clone()).collect();
  assert_eq!(paths, vec![json!("ARCHIVE.md"), json!("MEMORY.md")]);
  let index = listed[1].clone();
  assert_eq!(index["content"], "# Memory\n\nShips on Fridays.\n");
  assert_eq!(index["revision"], 1);
  let index_path = format!("{memory}/{}", index["id"].as_str().unwrap());

  let (status, saved) = call(
    &app,
    "PUT",
    &index_path,
    Some("ada"),
    Some(json!({ "content": "Ships on Thursdays.", "expectedRevision": 1 })),
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!((&saved["content"], &saved["revision"]), (&json!("Ships on Thursdays."), &json!(2)));
  assert_eq!(
    call(
      &app,
      "PUT",
      &index_path,
      Some("ada"),
      Some(json!({ "content": "Stale", "expectedRevision": 1 }))
    )
    .await
    .0,
    StatusCode::CONFLICT,
    "a save from a revision another save replaced is refused"
  );
  assert_eq!(
    call(&app, "GET", &memory, Some("ada"), None).await.1[1]["content"],
    "Ships on Thursdays."
  );
  assert_eq!(
    call(&app, "DELETE", &index_path, Some("ada"), None).await.0,
    StatusCode::BAD_REQUEST,
    "the index is edited, never deleted"
  );

  let (status, token) = call(&app, "POST", &format!("{index_path}/download-token"), Some("ada"), None).await;
  assert_eq!(status, StatusCode::CREATED);
  let download = format!("/api/v1/memory/download?token={}", token["token"].as_str().unwrap());
  assert_eq!(
    fetch_text(&app, &download).await,
    (StatusCode::OK, "Ships on Thursdays.".to_owned())
  );
  assert_eq!(
    fetch_text(&app, &download).await.0,
    StatusCode::NOT_FOUND,
    "a download token works once"
  );

  let archive_path = format!("{memory}/{}", listed[0]["id"].as_str().unwrap());
  for (method, path, body) in [
    ("GET", memory.clone(), None),
    ("PUT", index_path.clone(), Some(json!({ "content": "Bob's" }))),
    ("DELETE", archive_path.clone(), None),
    ("POST", format!("{index_path}/download-token"), None),
  ] {
    assert_eq!(
      call(&app, method, &path, Some("bob"), body).await.0,
      StatusCode::NOT_FOUND,
      "{method} {path} in another person's space"
    );
  }
  assert_eq!(
    call(&app, "DELETE", &archive_path, Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, "DELETE", &archive_path, Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
}

#[test_context(Database)]
#[tokio::test]
async fn a_memory_provider_connects_keeps_its_secrets_and_disconnects_per_copy(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  let bobs = sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let provider = "/api/v1/me/memory/provider";
  let (status, providers) = call(&app, "GET", "/api/v1/memory/providers", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(providers[0]["id"], "supermemory");
  assert_eq!(call(&app, "GET", provider, Some("ada"), None).await, (StatusCode::OK, Value::Null));

  let connection = json!({
    "provider": "supermemory",
    "settings": { "mode": "local", "baseUrl": "https://memory.example" },
    "credentials": { "apiKey": "sm_secret-key" },
    "defaultMemoryScope": "shared",
  });
  let (status, connected) = call(&app, "PUT", provider, Some("ada"), Some(connection)).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (
      &connected["settings"],
      &connected["defaultMemoryScope"],
      &connected["connectionLabel"]
    ),
    (
      &json!({ "mode": "local", "baseUrl": "https://memory.example" }),
      &json!("shared"),
      &json!("Self-hosted (https://memory.example)")
    ),
    "secrets are never answered"
  );
  let client = database.pool.get().await.unwrap();
  let sealed: Vec<u8> = client
    .query_one("SELECT credentials FROM memory_providers", &[])
    .await
    .unwrap()
    .get(0);
  assert!(
    !sealed.windows(13).any(|window| window == b"sm_secret-key"),
    "secrets are stored sealed"
  );

  let refused = json!({ "provider": "supermemory", "settings": { "mode": "cloud" }, "credentials": {} });
  assert_eq!(
    call(&app, "PUT", provider, Some("ada"), Some(refused)).await.0,
    StatusCode::BAD_REQUEST,
    "a required secret is required"
  );
  let unknown = json!({ "provider": "elsewhere", "settings": {}, "credentials": {} });
  assert_eq!(
    call(&app, "PUT", provider, Some("ada"), Some(unknown)).await.0,
    StatusCode::BAD_REQUEST
  );

  let same_place = json!({ "settings": { "mode": "local", "baseUrl": "https://memory.example/" } });
  assert_eq!(
    call(&app, "PATCH", provider, Some("ada"), Some(same_place)).await.0,
    StatusCode::OK,
    "a secret left out stays while its destination is the same"
  );
  let elsewhere = json!({ "settings": { "mode": "local", "baseUrl": "https://other.example" } });
  assert_eq!(
    call(&app, "PATCH", provider, Some("ada"), Some(elsewhere)).await.0,
    StatusCode::BAD_REQUEST,
    "a secret never follows the connection somewhere else"
  );
  let (status, scoped) = call(
    &app,
    "PUT",
    &format!("{provider}/scope"),
    Some("ada"),
    Some(json!({ "defaultMemoryScope": "isolated" })),
  )
  .await;
  assert_eq!((status, &scoped["defaultMemoryScope"]), (StatusCode::OK, &json!("isolated")));

  assert_eq!(
    call(&app, "GET", provider, Some("bob"), None).await.1,
    Value::Null,
    "connections are each person's own"
  );
  let space_provider = format!("/api/v1/spaces/{space}/memory/provider");
  assert_eq!(call(&app, "GET", &space_provider, Some("ada"), None).await.1, Value::Null);
  assert_eq!(call(&app, "GET", &space_provider, Some("bob"), None).await.0, StatusCode::NOT_FOUND);
  let own = json!({ "provider": "mnemoverse", "settings": {}, "credentials": { "apiKey": "mk_live_12345678" } });
  assert_eq!(
    call(
      &app,
      "PUT",
      &format!("/api/v1/spaces/{bobs}/memory/provider"),
      Some("ada"),
      Some(own.clone())
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  let (status, spaces_own) = call(&app, "PUT", &space_provider, Some("ada"), Some(own)).await;
  assert_eq!((status, &spaces_own["provider"]), (StatusCode::OK, &json!("mnemoverse")));
  assert_eq!(
    call(&app, "GET", provider, Some("ada"), None).await.1["provider"],
    "supermemory",
    "the account's stays"
  );

  assert_eq!(call(&app, "DELETE", provider, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(call(&app, "GET", provider, Some("ada"), None).await.1, Value::Null);
  assert_eq!(
    call(&app, "GET", &space_provider, Some("ada"), None).await.1["provider"],
    "mnemoverse"
  );
  assert_eq!(
    call(&app, "PATCH", provider, Some("ada"), Some(json!({ "settings": {} }))).await.0,
    StatusCode::NOT_FOUND,
    "nothing connected is nothing to change"
  );
}

async fn speech_server() -> String {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = listener.local_addr().unwrap();
  let keyed = |headers: &HeaderMap| headers.get("authorization").and_then(|value| value.to_str().ok()) == Some("Bearer sk-speech");
  let app = Router::new()
    .route(
      "/v1/models",
      get(move |headers: HeaderMap| async move {
        if keyed(&headers) {
          StatusCode::OK
        } else {
          StatusCode::UNAUTHORIZED
        }
      }),
    )
    .route(
      "/v1/audio/voices",
      get(|| async { axum::Json(json!({ "voices": ["am_michael", "af_heart"] })) }),
    )
    .route(
      "/v1/audio/speech",
      axum::routing::post(|| async { ([("content-type", "audio/mpeg")], vec![0xff_u8, 0xfb, 0x90, 0x00]) }),
    );
  tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
  format!("http://{address}/v1")
}

#[test_context(Database)]
#[tokio::test]
async fn a_voice_connects_through_its_provider_speaks_a_sample_and_stays_its_owners(database: &mut Database) {
  let api = api(database).await;
  let ada_space = sign_in_without_model(&api, "ada").await;
  sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let base_url = speech_server().await;
  let provider = "/api/v1/me/voice/providers/openai-compatible";

  let (status, catalog) = call(&app, "GET", "/api/v1/voice/catalog", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert!(catalog.as_array().unwrap().iter().any(|entry| entry["id"] == "openai-compatible"));

  let refused = call(
    &app,
    "PUT",
    provider,
    Some("ada"),
    Some(json!({ "apiKey": "sk-wrong", "baseUrl": base_url })),
  )
  .await
  .0;
  assert_eq!(refused, StatusCode::BAD_REQUEST, "the server rejects the key");
  let (status, connected) = call(
    &app,
    "PUT",
    provider,
    Some("ada"),
    Some(json!({ "apiKey": "sk-speech", "baseUrl": base_url })),
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (connected["voiceId"].as_str(), connected["isDefault"].as_bool()),
    (Some("af_heart"), Some(true))
  );
  assert_eq!(connected["endpoint"], json!(base_url));

  let (_, credentials) = call(&app, "GET", "/api/v1/me/voice/credentials", Some("ada"), None).await;
  assert_eq!(credentials.as_array().unwrap().len(), 1);
  assert!(!credentials.to_string().contains("sk-speech"), "the key never leaves the server");

  let (status, voice) = call(
    &app,
    "PUT",
    "/api/v1/me/voice/voice",
    Some("ada"),
    Some(json!({ "voiceId": "am_michael" })),
  )
  .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(
    (voice["ready"].as_bool(), voice["voiceId"].as_str()),
    (Some(true), Some("am_michael"))
  );

  let sample = Request::builder()
    .method("POST")
    .uri("/api/v1/me/voice/speak")
    .header("authorization", format!("Bearer {}", token("ada")))
    .header("content-type", "application/json")
    .body(Body::from(json!({ "text": "Hi, this is how I'll sound." }).to_string()))
    .unwrap();
  let response = app.clone().oneshot(sample).await.unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(response.headers()["content-type"], "audio/mpeg");
  assert_eq!(
    to_bytes(response.into_body(), usize::MAX).await.unwrap().as_ref(),
    [0xff, 0xfb, 0x90, 0x00]
  );

  let (status, bob_credentials) = call(&app, "GET", "/api/v1/me/voice/credentials", Some("bob"), None).await;
  assert_eq!((status, bob_credentials), (StatusCode::OK, json!([])));
  let bob_speaks = call(&app, "POST", "/api/v1/me/voice/speak", Some("bob"), Some(json!({ "text": "Hi" })))
    .await
    .0;
  assert_eq!(bob_speaks, StatusCode::BAD_REQUEST, "nothing to speak with");
  let foreign = call(
    &app,
    "GET",
    &format!("/api/v1/spaces/{ada_space}/voice/credentials"),
    Some("bob"),
    None,
  )
  .await
  .0;
  assert_eq!(foreign, StatusCode::NOT_FOUND);

  assert_eq!(call(&app, "DELETE", provider, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  let (_, after) = call(&app, "GET", "/api/v1/me/voice/credentials", Some("ada"), None).await;
  assert_eq!(after, json!([]));
  let (_, status_after) = call(&app, "GET", "/api/v1/me/voice/status", Some("ada"), None).await;
  assert_eq!(status_after["configured"], json!(false));
}

async fn team(app: &Router, subject: &str) -> String {
  let (status, organization) = call(app, "POST", "/api/v1/orgs", Some(subject), Some(json!({ "name": "Team" }))).await;
  assert_eq!(status, StatusCode::CREATED);
  organization["id"].as_str().unwrap().to_owned()
}

fn invitation_token(url: &Value) -> String {
  url.as_str().unwrap().rsplit('/').next().unwrap().to_owned()
}

async fn organizations_json(api: &Api, subject: &str) -> Value {
  serde_json::to_value(organizations(api, subject).await).unwrap()
}

#[test_context(Database)]
#[tokio::test]
async fn an_invitation_link_brings_its_invitee_in_once_and_managers_change_and_remove_members(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob", "carol"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.clone().router();
  let org = team(&app, "ada").await;
  let members = format!("/api/v1/orgs/{org}/members");
  let invitations = format!("/api/v1/orgs/{org}/invitations");

  let (status, link) = call(
    &app,
    "POST",
    &invitations,
    Some("ada"),
    Some(json!({ "email": " Bob@Example.com " })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);
  assert!(link["url"].as_str().unwrap().starts_with("http://web.test/join/"));
  let token = invitation_token(&link["url"]);
  for (body, why) in [
    (json!({ "email": "not an address" }), "a malformed address"),
    (json!({}), "no address"),
  ] {
    assert_eq!(
      call(&app, "POST", &invitations, Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  assert_eq!(
    call(&app, "POST", &invitations, Some("ada"), Some(json!({ "email": "ada@example.com" })))
      .await
      .0,
    StatusCode::CONFLICT,
    "an address already in"
  );
  assert_eq!(call(&app, "GET", &members, Some("carol"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(
      &app,
      "POST",
      &invitations,
      Some("carol"),
      Some(json!({ "email": "dan@example.com" }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );

  let (_, listed) = call(&app, "GET", &members, Some("ada"), None).await;
  assert_eq!(listed["canManage"], json!(true));
  assert_eq!(listed["invitations"][0]["email"], json!("bob@example.com"));
  assert_eq!(listed["invitations"][0]["url"], link["url"], "the link copies again");

  let preview = format!("/api/v1/invitations/{token}");
  let accept = format!("{preview}/accept");
  assert_eq!(call(&app, "GET", &preview, Some("carol"), None).await.0, StatusCode::FORBIDDEN);
  assert_eq!(call(&app, "POST", &accept, Some("carol"), None).await.0, StatusCode::FORBIDDEN);
  assert_eq!(
    call(&app, "GET", &preview, Some("bob"), None).await.1,
    json!({ "organizationName": "Team", "inviterName": "ada" })
  );
  let (status, joined) = call(&app, "POST", &accept, Some("bob"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(joined["organizationId"], json!(org));
  assert_eq!(
    call(&app, "POST", &accept, Some("bob"), None).await.0,
    StatusCode::NOT_FOUND,
    "a link works once"
  );
  let bob_orgs = organizations_json(&api, "bob").await;
  let bob_team = bob_orgs.as_array().unwrap().iter().find(|o| o["id"] == json!(org)).unwrap();
  assert_eq!(bob_team["role"], json!("member"));
  assert_eq!(bob_team["spaces"].as_array().unwrap().len(), 1, "only a space of their own");
  assert_eq!(bob_team["spaces"][0]["id"], joined["spaceId"]);

  let (_, listed) = call(&app, "GET", &members, Some("bob"), None).await;
  let bob_id = listed["members"][1]["userId"].as_str().unwrap().to_owned();
  assert_eq!(listed["canManage"], json!(false));
  assert_eq!(listed["invitations"], json!([]));
  assert_eq!(
    listed["members"]
      .as_array()
      .unwrap()
      .iter()
      .map(|m| (m["role"].clone(), m["manageable"].clone()))
      .collect::<Vec<_>>(),
    vec![(json!("owner"), json!(false)), (json!("member"), json!(false))]
  );
  let role = format!("{members}/{bob_id}/role");
  assert_eq!(
    call(&app, "PUT", &role, Some("bob"), Some(json!({ "role": "admin" }))).await.0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    call(&app, "PUT", &role, Some("ada"), Some(json!({ "role": "owner" }))).await.0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    call(&app, "PUT", &role, Some("ada"), Some(json!({ "role": "admin" }))).await.0,
    StatusCode::NO_CONTENT
  );
  let (_, listed) = call(&app, "GET", &members, Some("bob"), None).await;
  let ada_id = listed["members"][0]["userId"].as_str().unwrap().to_owned();
  assert_eq!(listed["canManage"], json!(true), "an admin manages");
  assert_eq!(
    call(
      &app,
      "PUT",
      &format!("{members}/{ada_id}/role"),
      Some("bob"),
      Some(json!({ "role": "member" }))
    )
    .await
    .0,
    StatusCode::BAD_REQUEST,
    "the owner's role never changes"
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{members}/{ada_id}"), Some("bob"), None).await.0,
    StatusCode::BAD_REQUEST,
    "the owner is never removed"
  );
  let (_, sent) = call(&app, "POST", &invitations, Some("bob"), Some(json!({ "email": "dan@example.com" }))).await;
  assert_eq!(
    call(&app, "PUT", &role, Some("ada"), Some(json!({ "role": "member" }))).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(
      &app,
      "GET",
      &format!("/api/v1/invitations/{}", invitation_token(&sent["url"])),
      Some("bob"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "someone made a member leaves no invitation open"
  );

  let (_, again) = call(
    &app,
    "POST",
    &invitations,
    Some("ada"),
    Some(json!({ "email": "carol@example.com" })),
  )
  .await;
  let (_, listed) = call(&app, "GET", &members, Some("ada"), None).await;
  let carol_invitation = listed["invitations"][0]["id"].as_str().unwrap().to_owned();
  assert_eq!(
    call(&app, "DELETE", &format!("{invitations}/{carol_invitation}"), Some("ada"), None)
      .await
      .0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(
      &app,
      "POST",
      &format!("/api/v1/invitations/{}/accept", invitation_token(&again["url"])),
      Some("carol"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "a cancelled link stops working"
  );

  assert_eq!(
    call(&app, "DELETE", &format!("{members}/{bob_id}"), Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(call(&app, "GET", &members, Some("bob"), None).await.0, StatusCode::NOT_FOUND);
  let bob_orgs = organizations_json(&api, "bob").await;
  assert!(bob_orgs.as_array().unwrap().iter().all(|o| o["id"] != json!(org)));
  let ada_orgs = organizations_json(&api, "ada").await;
  let ada_team = ada_orgs.as_array().unwrap().iter().find(|o| o["id"] == json!(org)).unwrap();
  assert!(
    ada_team["spaces"].as_array().unwrap().iter().any(|s| s["id"] == joined["spaceId"]),
    "the removed member's own space passes to the remover"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn an_invitation_emails_its_link_and_the_emailed_link_brings_the_invitee_in(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.clone().router();
  let name = format!("Team {}", Uuid::now_v7());
  let (_, organization) = call(&app, "POST", "/api/v1/orgs", Some("ada"), Some(json!({ "name": name }))).await;
  let org = organization["id"].as_str().unwrap().to_owned();
  let (status, link) = call(
    &app,
    "POST",
    &format!("/api/v1/orgs/{org}/invitations"),
    Some("ada"),
    Some(json!({ "email": "bob@example.com" })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);

  let mailpit = Url::parse(&env::var("PAIRIDAEZA_TEST_MAILPIT_URL").unwrap()).unwrap();
  let mut search = mailpit.join("api/v1/search").unwrap();
  search.query_pairs_mut().append_pair("query", &format!("subject:\"{name}\""));
  let found: Value = reqwest::get(search)
    .await
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .await
    .unwrap();
  assert_eq!(found["messages_count"], json!(1), "one email for one invitation");
  let summary = &found["messages"][0];
  assert_eq!(summary["Subject"], json!(format!("ada invited you to {name}")));
  let from: Mailbox = env::var("PAIRIDAEZA_EMAIL__FROM").unwrap().parse().unwrap();
  assert_eq!(summary["From"]["Address"], json!(from.email().as_str()));
  assert_eq!(summary["To"].as_array().unwrap().len(), 1);
  assert_eq!(summary["To"][0]["Address"], json!("bob@example.com"));

  let id = summary["ID"].as_str().unwrap();
  let message: Value = reqwest::get(mailpit.join(&format!("api/v1/message/{id}")).unwrap())
    .await
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .await
    .unwrap();
  let text = message["Text"].as_str().unwrap();
  assert!(text.contains(&format!("ada invited you to join {name} on Pairidaeza.")), "{text}");
  let emailed = text.lines().find(|line| line.starts_with("http://web.test/join/")).unwrap();
  assert_eq!(
    emailed,
    link["url"].as_str().unwrap(),
    "the email carries the link the invitation answered"
  );

  let token = emailed.rsplit('/').next().unwrap();
  let (status, joined) = call(&app, "POST", &format!("/api/v1/invitations/{token}/accept"), Some("bob"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(joined["organizationId"], json!(org));
  let bob_orgs = organizations_json(&api, "bob").await;
  let bob_team = bob_orgs.as_array().unwrap().iter().find(|o| o["id"] == json!(org)).unwrap();
  assert_eq!(bob_team["role"], json!("member"));
}

#[test_context(Database)]
#[tokio::test]
async fn an_invitation_whose_email_is_not_sent_fails_and_stays_open(database: &mut Database) {
  let unreachable = EmailSettings {
    transport: EmailTransportKind::Smtp,
    smtp_url: Some("smtp://127.0.0.1:1".to_owned().into()),
    resend_api_key: None,
    from: env::var("PAIRIDAEZA_EMAIL__FROM").unwrap(),
  };
  let api = api_sending(database, unreachable.mail().unwrap()).await;
  sign_in_without_model(&api, "ada").await;
  let app = api.clone().router();
  let org = team(&app, "ada").await;
  let (status, _) = call(
    &app,
    "POST",
    &format!("/api/v1/orgs/{org}/invitations"),
    Some("ada"),
    Some(json!({ "email": "bob@example.com" })),
  )
  .await;
  assert_eq!(status, StatusCode::BAD_GATEWAY);
  let (_, listed) = call(&app, "GET", &format!("/api/v1/orgs/{org}/members"), Some("ada"), None).await;
  assert_eq!(
    listed["invitations"].as_array().unwrap().len(),
    1,
    "the invitation stays, its link to copy"
  );
  assert_eq!(listed["invitations"][0]["email"], json!("bob@example.com"));
}

#[test_context(Database)]
#[tokio::test]
async fn a_space_owner_adds_invites_and_removes_people_sets_its_policy_and_exports_its_bots(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob", "carol", "dan"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.clone().router();
  let org = team(&app, "ada").await;
  let ada_orgs = organizations_json(&api, "ada").await;
  let space = ada_orgs.as_array().unwrap().iter().find(|o| o["id"] == json!(org)).unwrap()["spaces"][0]["id"]
    .as_str()
    .unwrap()
    .to_owned();
  let members = format!("/api/v1/spaces/{space}/members");
  let invites = format!("/api/v1/spaces/{space}/invites");

  let (_, link) = call(
    &app,
    "POST",
    &format!("/api/v1/orgs/{org}/invitations"),
    Some("ada"),
    Some(json!({ "email": "bob@example.com" })),
  )
  .await;
  let joined = format!("/api/v1/invitations/{}/accept", invitation_token(&link["url"]));
  assert_eq!(call(&app, "POST", &joined, Some("bob"), None).await.0, StatusCode::OK);

  let (status, listed) = call(&app, "GET", &members, Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(listed["canManage"], json!(true));
  assert_eq!(listed["organizationName"], json!("Team"));
  assert_eq!(listed["openInvites"], json!(0));
  let addable = listed["addable"].as_array().unwrap();
  assert_eq!(addable.len(), 1, "bob, in the organization and not the space");
  let bob_id = addable[0]["userId"].as_str().unwrap().to_owned();
  assert_eq!(call(&app, "GET", &members, Some("carol"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "POST", &members, Some("carol"), Some(json!({ "userId": bob_id })))
      .await
      .0,
    StatusCode::NOT_FOUND,
    "another person's space"
  );
  assert_eq!(
    call(&app, "POST", &members, Some("ada"), Some(json!({ "userId": bob_id }))).await.0,
    StatusCode::NO_CONTENT
  );
  let (_, listed) = call(&app, "GET", &members, Some("bob"), None).await;
  assert_eq!(listed["canManage"], json!(false));
  assert_eq!(listed["addable"], json!([]));
  assert_eq!(
    listed["members"]
      .as_array()
      .unwrap()
      .iter()
      .map(|m| m["role"].clone())
      .collect::<Vec<_>>(),
    vec![json!("owner"), json!("member")]
  );
  assert_eq!(
    call(&app, "POST", &invites, Some("bob"), Some(json!({}))).await.0,
    StatusCode::FORBIDDEN
  );

  let (status, invite) = call(&app, "POST", &invites, Some("ada"), Some(json!({}))).await;
  assert_eq!(status, StatusCode::CREATED);
  assert!(invite["url"].as_str().unwrap().starts_with("http://web.test/invite/"));
  assert_eq!(invite["emailed"], json!(false));
  let token = invitation_token(&invite["url"]);
  assert_eq!(call(&app, "GET", &members, Some("ada"), None).await.1["openInvites"], json!(1));
  let (status, preview) = call(&app, "GET", &format!("/api/v1/space-invites/{token}"), Some("carol"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(preview["alreadyMember"], json!(false));
  assert_eq!(preview["inviterName"], json!("ada"));
  let accept = format!("/api/v1/space-invites/{token}/accept");
  assert_eq!(call(&app, "POST", &accept, Some("carol"), None).await.0, StatusCode::OK);
  assert_eq!(
    call(&app, "POST", &accept, Some("dan"), None).await.0,
    StatusCode::NOT_FOUND,
    "a link works once"
  );
  let (_, listed) = call(&app, "GET", &members, Some("ada"), None).await;
  let carol = listed["members"]
    .as_array()
    .unwrap()
    .iter()
    .find(|m| m["email"] == json!("carol@example.com"))
    .unwrap();
  assert_eq!(carol["guest"], json!(true));
  let carol_id = carol["userId"].as_str().unwrap().to_owned();

  let (_, spare) = call(&app, "POST", &invites, Some("ada"), Some(json!({}))).await;
  assert_eq!(call(&app, "DELETE", &invites, Some("ada"), None).await.0, StatusCode::NO_CONTENT);
  assert_eq!(
    call(
      &app,
      "POST",
      &format!("/api/v1/space-invites/{}/accept", invitation_token(&spare["url"])),
      Some("dan"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "a cancelled link stops working"
  );

  let policy = format!("/api/v1/spaces/{space}/policy");
  let (_, read) = call(&app, "GET", &policy, Some("bob"), None).await;
  assert_eq!(
    read,
    json!({ "model": null, "membersCreateBots": true, "allowedTools": null, "canEdit": false, "tools": [] })
  );
  let locked = json!({ "model": null, "membersCreateBots": false, "allowedTools": null });
  assert_eq!(
    call(&app, "PUT", &policy, Some("bob"), Some(locked.clone())).await.0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(call(&app, "GET", &policy, Some("dan"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(
      &app,
      "PUT",
      &policy,
      Some("ada"),
      Some(json!({ "model": null, "membersCreateBots": true, "allowedTools": ["nope"] }))
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  let unlockable = json!({ "model": { "provider": "openai", "modelId": "gpt-5" }, "membersCreateBots": true, "allowedTools": null });
  assert_eq!(
    call(&app, "PUT", &policy, Some("ada"), Some(unlockable)).await.0,
    StatusCode::BAD_REQUEST,
    "a model the deployment does not run for everyone"
  );
  let (status, saved) = call(&app, "PUT", &policy, Some("ada"), Some(locked)).await;
  assert_eq!((status, saved["canEdit"].clone()), (StatusCode::OK, json!(true)));
  let create = json!({ "spaceId": space, "parentBotId": null, "definition": { "name": "Helper", "color": "#123456" } });
  assert_eq!(
    call(&app, "POST", "/api/v1/bots", Some("bob"), Some(create.clone())).await.0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    call(&app, "POST", "/api/v1/bots", Some("ada"), Some(create)).await.0,
    StatusCode::CREATED
  );

  let voice = format!("/api/v1/spaces/{space}/voice");
  assert_eq!(call(&app, "GET", &voice, Some("bob"), None).await.1, json!({ "overridden": false }));
  assert_eq!(
    call(&app, "PUT", &voice, Some("bob"), Some(json!({ "overridden": true }))).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(call(&app, "GET", &voice, Some("bob"), None).await.1, json!({ "overridden": true }));
  assert_eq!(
    call(&app, "GET", &voice, Some("ada"), None).await.1,
    json!({ "overridden": false }),
    "one member's copy"
  );
  assert_eq!(call(&app, "GET", &voice, Some("dan"), None).await.0, StatusCode::NOT_FOUND);

  let (_, bots) = call(&app, "GET", "/api/v1/bots", Some("ada"), None).await;
  let ids: Vec<Value> = bots
    .as_array()
    .unwrap()
    .iter()
    .filter(|b| b["spaceId"] == json!(space))
    .map(|b| b["id"].clone())
    .collect();
  let export = format!("/api/v1/spaces/{space}/bots/export-token");
  assert_eq!(
    call(&app, "POST", &export, Some("dan"), Some(json!({ "botIds": ids }))).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(
      &app,
      "POST",
      &export,
      Some("ada"),
      Some(json!({ "botIds": [Uuid::now_v7().to_string()] }))
    )
    .await
    .0,
    StatusCode::NOT_FOUND,
    "a bot that is not the space's"
  );
  let (status, granted) = call(&app, "POST", &export, Some("ada"), Some(json!({ "botIds": ids }))).await;
  assert_eq!(status, StatusCode::CREATED);
  let download = format!("/api/v1/bots/export?token={}", granted["token"].as_str().unwrap());
  let response = app
    .clone()
    .oneshot(Request::builder().uri(&download).body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(response.headers()["content-type"], "application/zip");
  assert!(to_bytes(response.into_body(), usize::MAX).await.unwrap().starts_with(b"PK"));
  assert_eq!(
    call(&app, "GET", &download, None, None).await.0,
    StatusCode::NOT_FOUND,
    "the token works once"
  );

  let (status, left) = call(&app, "POST", &format!("/api/v1/spaces/{space}/leave"), Some("bob"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_ne!(left["activeSpaceId"], json!(space));
  assert_eq!(call(&app, "GET", &members, Some("bob"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "POST", &format!("/api/v1/spaces/{space}/leave"), Some("ada"), None)
      .await
      .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{members}/{carol_id}"), Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  let carol_orgs = organizations_json(&api, "carol").await;
  assert!(
    carol_orgs.as_array().unwrap().iter().all(|o| o["id"] != json!(org)),
    "a guest in none of its spaces leaves the organization"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn allowed_domains_limit_who_is_invited_and_who_joins(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.router();
  let org = team(&app, "ada").await;
  let domains = format!("/api/v1/orgs/{org}/allowed-domains");
  let invitations = format!("/api/v1/orgs/{org}/invitations");
  let (_, link) = call(&app, "POST", &invitations, Some("ada"), Some(json!({ "email": "bob@example.com" }))).await;

  for bad in ["example", "*.example.com", "https://example.com"] {
    assert_eq!(
      call(&app, "POST", &domains, Some("ada"), Some(json!({ "domain": bad }))).await.0,
      StatusCode::BAD_REQUEST,
      "{bad}"
    );
  }
  assert_eq!(
    call(&app, "POST", &domains, Some("bob"), Some(json!({ "domain": "corp.test" })))
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  let (status, saved) = call(&app, "POST", &domains, Some("ada"), Some(json!({ "domain": "@Corp.Test" }))).await;
  assert_eq!((status, saved), (StatusCode::OK, json!({ "allowedDomains": ["corp.test"] })));
  assert_eq!(
    call(&app, "POST", &domains, Some("ada"), Some(json!({ "domain": "corp.test" })))
      .await
      .1,
    json!({ "allowedDomains": ["corp.test"] }),
    "adding one twice changes nothing"
  );
  assert_eq!(
    call(&app, "POST", &invitations, Some("ada"), Some(json!({ "email": "dan@example.com" })))
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    call(
      &app,
      "POST",
      &format!("/api/v1/invitations/{}/accept", invitation_token(&link["url"])),
      Some("bob"),
      None
    )
    .await,
    (StatusCode::FORBIDDEN, Value::Null),
    "an earlier invitation outside the domains is refused when opened"
  );
  assert_eq!(
    call(&app, "GET", &format!("/api/v1/orgs/{org}/members"), Some("ada"), None).await.1["allowedDomains"],
    json!(["corp.test"])
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{domains}/corp.test"), Some("ada"), None).await.1,
    json!({ "allowedDomains": [] })
  );
  assert_eq!(
    call(
      &app,
      "POST",
      &format!("/api/v1/invitations/{}/accept", invitation_token(&link["url"])),
      Some("bob"),
      None
    )
    .await
    .0,
    StatusCode::OK,
    "removing the last domain lets anyone in again"
  );
}

#[test_context(Database)]
#[tokio::test]
async fn the_activity_log_pages_newest_first_shows_members_their_own_and_exports_once(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob", "carol"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.clone().router();
  let org = team(&app, "ada").await;
  let (_, link) = call(
    &app,
    "POST",
    &format!("/api/v1/orgs/{org}/invitations"),
    Some("ada"),
    Some(json!({ "email": "bob@example.com" })),
  )
  .await;
  call(
    &app,
    "POST",
    &format!("/api/v1/invitations/{}/accept", invitation_token(&link["url"])),
    Some("bob"),
    None,
  )
  .await;
  let organization = organizations_json(&api, "ada").await;
  let revision = organization.as_array().unwrap().iter().find(|o| o["id"] == json!(org)).unwrap()["revision"].clone();
  call(
    &app,
    "PUT",
    &format!("/api/v1/orgs/{org}"),
    Some("ada"),
    Some(json!({ "revision": revision, "name": "Crew" })),
  )
  .await;

  let log = format!("/api/v1/orgs/{org}/audit-events");
  let (status, first) = call(&app, "GET", &format!("{log}?limit=2"), Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  let actions = |page: &Value| {
    page["events"]
      .as_array()
      .unwrap()
      .iter()
      .map(|e| e["action"].clone())
      .collect::<Vec<_>>()
  };
  assert_eq!(
    actions(&first),
    vec![json!("organization.renamed"), json!("organization.member.joined")]
  );
  assert_eq!(first["events"][0]["actorLabel"], json!("ada"));
  assert_eq!(first["events"][0]["targetLabel"], json!("Crew"));
  let cursor = first["nextCursor"].as_str().unwrap();
  let (_, second) = call(&app, "GET", &format!("{log}?limit=2&cursor={cursor}"), Some("ada"), None).await;
  assert_eq!(
    actions(&second),
    vec![json!("organization.invitation.created"), json!("organization.created")]
  );
  assert_eq!(second["nextCursor"], Value::Null);
  assert_eq!(
    actions(&call(&app, "GET", &log, Some("bob"), None).await.1),
    vec![json!("organization.member.joined")],
    "a member reads only their own events"
  );
  assert_eq!(call(&app, "GET", &log, Some("carol"), None).await.0, StatusCode::NOT_FOUND);
  assert_eq!(
    call(&app, "GET", &format!("{log}?limit=0"), Some("ada"), None).await.0,
    StatusCode::BAD_REQUEST
  );

  let token_path = format!("{log}/export-token");
  assert_eq!(call(&app, "POST", &token_path, Some("carol"), None).await.0, StatusCode::NOT_FOUND);
  let (status, token) = call(&app, "POST", &token_path, Some("ada"), None).await;
  assert_eq!(status, StatusCode::CREATED);
  let export = format!("/api/v1/audit-events/export?token={}", token["token"].as_str().unwrap());
  let download = |uri: String| {
    let app = app.clone();
    async move {
      let response = app.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
      let status = response.status();
      (
        status,
        String::from_utf8(to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap(),
      )
    }
  };
  let (status, lines) = download(export.clone()).await;
  assert_eq!(status, StatusCode::OK);
  let exported: Vec<Value> = lines.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
  assert_eq!(exported.len(), 5);
  assert_eq!(exported[0]["action"], json!("audit_log.exported"), "the export is recorded first");
  assert_eq!(download(export).await.0, StatusCode::NOT_FOUND, "a token works once");
}

#[test_context(Database)]
#[tokio::test]
async fn shared_logins_are_managed_by_an_organizations_admins_for_its_own_bots(database: &mut Database) {
  let api = api(database).await;
  for subject in ["ada", "bob", "carol"] {
    sign_in_without_model(&api, subject).await;
  }
  let app = api.clone().router();
  let org = team(&app, "ada").await;
  let (_, link) = call(
    &app,
    "POST",
    &format!("/api/v1/orgs/{org}/invitations"),
    Some("ada"),
    Some(json!({ "email": "bob@example.com" })),
  )
  .await;
  call(
    &app,
    "POST",
    &format!("/api/v1/invitations/{}/accept", invitation_token(&link["url"])),
    Some("bob"),
    None,
  )
  .await;
  let logins = format!("/api/v1/orgs/{org}/shared-logins");
  let (status, settings) = call(&app, "GET", &logins, Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(settings["signInAvailable"], json!(false));
  assert_eq!(settings["logins"], json!([]));
  let bot = settings["agents"][0]["id"].clone();
  assert_eq!(call(&app, "GET", &logins, Some("bob"), None).await.0, StatusCode::FORBIDDEN);
  assert_eq!(call(&app, "GET", &logins, Some("carol"), None).await.0, StatusCode::NOT_FOUND);

  let carol_org = organizations_json(&api, "carol").await[0]["id"].clone();
  let carol_logins = format!("/api/v1/orgs/{}/shared-logins", carol_org.as_str().unwrap());
  let carol_bot = call(&app, "GET", &carol_logins, Some("carol"), None).await.1["agents"][0]["id"].clone();
  for (body, why) in [
    (json!({ "name": "CRM", "origin": "http://crm.test", "botIds": [] }), "plain HTTP"),
    (
      json!({ "name": "CRM", "origin": "https://crm.test:8443", "botIds": [] }),
      "another port",
    ),
    (
      json!({ "name": "CRM", "origin": "https://crm.test", "botIds": [carol_bot] }),
      "another organization's bot",
    ),
    (json!({ "name": "", "origin": "https://crm.test", "botIds": [] }), "no name"),
  ] {
    assert_eq!(
      call(&app, "POST", &logins, Some("ada"), Some(body)).await.0,
      StatusCode::BAD_REQUEST,
      "{why}"
    );
  }
  let (status, login) = call(
    &app,
    "POST",
    &logins,
    Some("ada"),
    Some(json!({ "name": "CRM", "origin": "https://crm.test/login", "botIds": [bot] })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(
    (login["origin"].clone(), login["botIds"].clone(), login["hasSession"].clone()),
    (json!("https://crm.test"), json!([bot]), json!(false))
  );
  let id = login["id"].as_str().unwrap();
  let agents = format!("{logins}/{id}/agents");
  assert_eq!(
    call(
      &app,
      "PUT",
      &agents,
      Some("ada"),
      Some(json!({ "botIds": [], "expectedBotIds": [] }))
    )
    .await
    .0,
    StatusCode::CONFLICT,
    "access changed since it was read"
  );
  assert_eq!(
    call(
      &app,
      "PUT",
      &agents,
      Some("ada"),
      Some(json!({ "botIds": [], "expectedBotIds": [bot] }))
    )
    .await
    .1["botIds"],
    json!([])
  );
  assert_eq!(
    call(&app, "PUT", &agents, Some("bob"), Some(json!({ "botIds": [] }))).await.0,
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{logins}/{id}/session"), Some("ada"), None).await.1["hasSession"],
    json!(false)
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{logins}/{id}"), Some("carol"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{logins}/{id}"), Some("ada"), None).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, "DELETE", &format!("{logins}/{id}"), Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
}

#[test_context(Database)]
#[tokio::test]
async fn usage_adds_up_a_persons_own_model_calls_by_range_bot_and_model(database: &mut Database) {
  let api = api(database).await;
  let space = sign_in_without_model(&api, "ada").await;
  let other = sign_in_without_model(&api, "bob").await;
  let app = api.router();
  let client = database.pool.get().await.unwrap();
  let space_id = Uuid::parse_str(&space).unwrap();
  let bot: Uuid = client
    .query_one("SELECT id FROM bots WHERE space_id = $1", &[&space_id])
    .await
    .unwrap()
    .get(0);
  let gone = Uuid::now_v7();
  let (first, second, old) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
  for (run, bot, provider, model, tokens, cost, days_ago) in [
    (first, bot, "ollama", "m1", Some((100_i64, 20_i64, 64_i64)), None, 0_i32),
    (first, bot, "ollama", "m1", Some((50, 10, 0)), None, 0),
    (second, gone, "openai", "m2", None, Some(0.5_f64), 10),
    (old, bot, "ollama", "m1", Some((900, 100, 0)), Some(0.25), 40),
  ] {
    let (input, output, cached) = tokens.map_or((None, None, None), |(i, o, c)| (Some(i), Some(o), Some(c)));
    let total = tokens.map(|(i, o, _)| i + o);
    client
      .execute(
        "INSERT INTO run_usage (organization_id, space_id, user_id, bot_id, run_id, provider, model, input_tokens, output_tokens,
           total_tokens, cached_tokens, cost_usd, created_at)
         SELECT s.organization_id, s.id, u.id, $2, $3, $4, $5, $6, $7, $8, $9, $10, now() - make_interval(days => $11)
         FROM spaces s, users u WHERE s.id = $1 AND u.subject = 'ada'",
        &[
          &space_id, &bot, &run, &provider, &model, &input, &output, &total, &cached, &cost, &days_ago,
        ],
      )
      .await
      .unwrap();
  }

  let (status, month) = call(&app, "GET", "/api/v1/me/usage", Some("ada"), None).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(month["range"], "30d", "thirty days when no range is asked for");
  assert_eq!(
    month["totals"],
    json!({ "runs": 2, "inputTokens": null, "outputTokens": null, "totalTokens": 180, "costUsd": null, "modelCalls": 3,
      "tokensPartial": true }),
    "a call without counts leaves the token total partial and the cost unknown"
  );
  assert_eq!(
    month["models"],
    json!([
      { "provider": "ollama", "model": "m1", "inputTokens": 150, "outputTokens": 30, "totalTokens": 180, "costUsd": null,
        "modelCalls": 2, "cachedTokens": 64 },
      { "provider": "openai", "model": "m2", "inputTokens": null, "outputTokens": null, "totalTokens": null, "costUsd": 0.5,
        "modelCalls": 1, "cachedTokens": null },
    ])
  );
  let bots: Vec<(Value, Value, Value)> = month["bots"]
    .as_array()
    .unwrap()
    .iter()
    .map(|bot| (bot["id"].clone(), bot["name"].clone(), bot["deleted"].clone()))
    .collect();
  assert_eq!(
    bots,
    vec![
      (json!(bot.to_string()), json!("Assistant"), json!(false)),
      (json!(gone.to_string()), Value::Null, json!(true)),
    ],
    "a deleted bot's calls still count, without its name"
  );
  assert_eq!(month["overTimeUnit"], "day");
  assert_eq!(
    month["overTime"].as_array().unwrap().len(),
    30,
    "every day of the range, quiet ones included"
  );
  assert_eq!(
    month["routines"],
    json!([{ "id": null, "name": null, "botName": null, "runs": 2, "inputTokens": null,
    "outputTokens": null, "totalTokens": null, "costUsd": null, "modelCalls": 3 }])
  );

  let week = call(&app, "GET", "/api/v1/me/usage?range=7d", Some("ada"), None).await.1;
  assert_eq!(week["totals"]["runs"], 1);
  let all = call(&app, "GET", "/api/v1/me/usage?range=all", Some("ada"), None).await.1;
  assert_eq!(all["totals"]["runs"], 3);
  assert_eq!(all["overTime"].as_array().unwrap().len(), 41, "from the first call's day to today");

  let path = format!("/api/v1/me/usage?provider=openai&model=m2&spaceId={space}");
  let narrowed = call(&app, "GET", &path, Some("ada"), None).await.1;
  assert_eq!(narrowed["totals"]["runs"], 1);
  assert_eq!(narrowed["models"].as_array().unwrap().len(), 1);
  assert_eq!(
    narrowed["bots"].as_array().unwrap().len(),
    2,
    "the selectors list everything in the range"
  );
  assert_eq!(narrowed["modelOptions"].as_array().unwrap().len(), 2);
  let by_bot = call(&app, "GET", &format!("/api/v1/me/usage?botId={bot}"), Some("ada"), None)
    .await
    .1;
  assert_eq!(by_bot["totals"]["modelCalls"], 2);

  let foreign = format!("/api/v1/me/usage?spaceId={other}");
  assert_eq!(
    call(&app, "GET", &foreign, Some("ada"), None).await.0,
    StatusCode::NOT_FOUND,
    "another person's space"
  );
  assert_eq!(
    call(&app, "GET", "/api/v1/me/usage?spaceId=not-an-id", Some("ada"), None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(&app, "GET", "/api/v1/me/usage?range=year", Some("ada"), None).await.0,
    StatusCode::BAD_REQUEST
  );
  let (status, theirs) = call(&app, "GET", "/api/v1/me/usage", Some("bob"), None).await;
  assert_eq!(
    (status, &theirs["totals"]["runs"], &theirs["bots"]),
    (StatusCode::OK, &json!(0), &json!([])),
    "only one's own calls"
  );
  assert_eq!(call(&app, "GET", "/api/v1/me/usage", None, None).await.0, StatusCode::UNAUTHORIZED);
}

#[test_context(Database)]
#[tokio::test]
async fn key_commands_run_against_the_configured_keys_while_the_identity_provider_is_unreachable(database: &mut Database) {
  // The configured secrets provider may reach its store over TLS; the entrypoint installs the same provider.
  let _installed = rustls::crypto::aws_lc_rs::default_provider().install_default();
  let mut config = Config::load().unwrap();
  config.auth.issuer = "http://127.0.0.1:1".into();
  config.database_url = SecretString::from(database.url.clone());

  let rotated = rotate_data_keys(&config).await.unwrap();
  let resealed = reseal_stored_values(&config).await.unwrap();
  let rewrapped = rewrap_data_keys(&config).await.unwrap();

  assert_eq!((rotated, resealed, rewrapped), (0, 0, 0), "a fresh database holds no keyring");
}
