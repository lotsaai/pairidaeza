//! Real API routes and provider-backed account data.

use crate::{
  Decoder, account, approvals, auth, bots, computers, credentials, memory, messages, mock_api::MockDocuments, organizations, routines,
  runs, search, sign_ins::SignIns, spaces, tenancy, threads, usage, vault, voice, workspace,
};
use axum::{Extension, Json, Router, extract::FromRef, routing::get};
use bot_runtime_rig::RigRuntime;
use pairidaezad_engine::{Admins, Engine as HostedEngine, Identity, PostgresHost};
use serde::Deserialize;
use std::sync::Arc;
#[cfg(test)]
pub(crate) use testing::{test_cipher, test_index};
use tokio_util::sync::CancellationToken;
use utoipa::{
  OpenApi as _,
  openapi::{
    OpenApi,
    security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
  },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_scalar::{Scalar, Servable};

/// The engine, hosting the bot runtime on Rig.
pub(crate) type Engine = HostedEngine<RigRuntime<PostgresHost>>;

#[derive(Clone, Deserialize)]
pub(crate) struct AccessClaims {
  pub(crate) iss: String,
  pub(crate) sub: String,
}

impl From<AccessClaims> for Identity {
  fn from(claims: AccessClaims) -> Self {
    Self {
      issuer: claims.iss,
      subject: claims.sub,
    }
  }
}

#[derive(Clone)]
pub(crate) struct Api {
  pub(crate) decoder: Decoder<AccessClaims>,
  pub(crate) http: reqwest::Client,
  pub(crate) userinfo: String,
  pub(crate) documents: MockDocuments,
  pub(crate) engine: Engine,
  /// Who administers the deployment.
  pub(crate) admins: Admins,
  /// Whether people see the deployment's computer settings.
  pub(crate) computer_settings_enabled: bool,
  /// Where the web app is served, which invitation links open.
  pub(crate) web_url: String,
  /// The sign-ins people started and have not finished reading.
  pub(crate) sign_ins: SignIns,
  /// Cancelled when the server stops, which ends the event streams it serves.
  pub(crate) stop: CancellationToken,
}

impl FromRef<Api> for Decoder<AccessClaims> {
  fn from_ref(input: &Api) -> Self {
    Arc::clone(&input.decoder)
  }
}

impl Api {
  pub(crate) fn router(self) -> Router {
    let versioned = OpenApiRouter::new()
      .merge(account::router())
      .merge(approvals::router())
      .merge(auth::router())
      .merge(bots::router())
      .merge(computers::router())
      .merge(credentials::router())
      .merge(memory::router())
      .merge(messages::router())
      .merge(organizations::router())
      .merge(routines::router())
      .merge(runs::router())
      .merge(search::router())
      .merge(spaces::router())
      .merge(tenancy::router())
      .merge(threads::router())
      .merge(usage::router())
      .merge(vault::router())
      .merge(voice::router())
      .merge(workspace::router());
    let (router, document) = OpenApiRouter::with_openapi(ApiDoc::openapi())
      .routes(routes!(health))
      .nest("/api/v1", versioned)
      .split_for_parts();
    router
      .with_state(self)
      .route("/api/v1/openapi.json", get(openapi))
      .merge(Scalar::with_url("/api/v1/docs", document.clone()))
      .layer(Extension(Arc::new(document)))
  }
}

#[derive(utoipa::OpenApi)]
#[openapi(info(title = "Pairidaeza API", version = "1.0.0"), modifiers(&BearerSecurity))]
struct ApiDoc;

struct BearerSecurity;

impl utoipa::Modify for BearerSecurity {
  fn modify(&self, openapi: &mut OpenApi) {
    openapi.components.get_or_insert_with(Default::default).add_security_scheme(
      "bearer",
      SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).bearer_format("JWT").build()),
    );
  }
}

#[utoipa::path(get, path = "/healthz", operation_id = "health", tag = "Health",
  responses((status = 200, body = String)))]
async fn health() -> &'static str {
  "ok"
}

async fn openapi(Extension(document): Extension<Arc<OpenApi>>) -> Json<OpenApi> {
  Json((*document).clone())
}

#[cfg(test)]
mod testing {
  use pairidaeza_cipher::ContentCipher;
  use pairidaeza_search::{SearchIndex, TextAnalyzer};
  use pairidaeza_secrets::{Keys, MasterKeyVersion, SymmetricKeyFormat, memory_secrets};
  use pairidaezad_storage::keyring_store;
  use secret_vault_value::SecretValue;
  use std::{num::NonZeroU32, sync::Arc};

  /// A cipher over the keyrings of the database `database_url`, wrapped by a fixed master key, for tests that build an `Api`
  /// without a secrets provider.
  pub(crate) async fn test_cipher(database_url: &str) -> ContentCipher {
    let secrets = memory_secrets([("master-key".to_owned(), SecretValue::from(format!("{}=", "A".repeat(43))))]);
    let master = MasterKeyVersion {
      version: NonZeroU32::MIN,
      secret: "master-key".into(),
    };
    let keys = Keys::local(secrets.as_ref(), "pairidaeza", &[master], SymmetricKeyFormat::Base64)
      .await
      .unwrap();
    ContentCipher::new(keyring_store(database_url).unwrap(), keys).unwrap()
  }

  /// A search index over `cipher`'s keyrings, with the dictionaries `search:prepare` downloads.
  pub(crate) fn test_index(cipher: &ContentCipher) -> SearchIndex {
    SearchIndex::new(cipher.clone(), Arc::new(TextAnalyzer::new().unwrap()))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
  };
  use deadpool_postgres::{Manager, Pool};
  use jsonwebtoken::{Algorithm, DecodingKey, Validation};
  use pairidaezad_storage::listener;
  use tokio_postgres::NoTls;
  use tower::ServiceExt;

  async fn router() -> Router {
    let cipher = test_cipher("host=127.0.0.1 dbname=unused sslmode=disable").await;
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_audience(&["api"]);
    let pool = Pool::builder(Manager::new("host=127.0.0.1 dbname=unused".parse().unwrap(), NoTls))
      .build()
      .unwrap();
    Api {
      decoder: Arc::new(crate::LocalDecoder::new(vec![DecodingKey::from_secret(b"isolated-api-key")], validation).unwrap()),
      http: reqwest::Client::new(),
      userinfo: "http://127.0.0.1:1/userinfo".into(),
      documents: MockDocuments::new().unwrap(),
      engine: Engine::new(
        pool,
        cipher.clone(),
        test_index(&cipher),
        listener("host=127.0.0.1 dbname=unused sslmode=disable").unwrap(),
        RigRuntime::new,
      ),
      admins: Admins::default(),
      computer_settings_enabled: false,
      web_url: "http://web.test".to_owned(),
      sign_ins: SignIns::default(),
      stop: CancellationToken::new(),
    }
    .router()
  }

  #[tokio::test]
  async fn documentation_is_public_and_describes_protected_typed_profile() {
    let app = router().await;
    let response = app
      .clone()
      .oneshot(Request::builder().uri("/api/v1/openapi.json").body(Body::empty()).unwrap())
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let document: serde_json::Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    let profile = &document["paths"]["/api/v1/user"]["get"];
    let user_schema = &profile["responses"]["200"]["content"]["application/json"]["schema"];
    assert_eq!(user_schema["properties"]["emailVerified"]["type"], "boolean");
    for field in ["id", "name", "email", "emailVerified"] {
      assert!(user_schema["required"].as_array().unwrap().contains(&serde_json::json!(field)));
    }
    assert_eq!(profile["security"][0]["bearer"], serde_json::json!([]));
    assert_eq!(document["components"]["securitySchemes"]["bearer"]["scheme"], "bearer");
    assert!(document["components"]["schemas"]["User"]["properties"]["emailVerified"].is_object());
    let bot_fields = ["id", "spaceId", "isDefault", "revision", "createdAt", "updatedAt"];
    for (path, method, statuses) in [
      ("/api/v1/bots", "post", &["201"][..]),
      ("/api/v1/bots/{id}", "get", &["200"][..]),
      ("/api/v1/bots/{id}", "put", &["200", "409"][..]),
    ] {
      for status in statuses {
        let schema = &document["paths"][path][method]["responses"][status]["content"]["application/json"]["schema"];
        let metadata = schema["allOf"]
          .as_array()
          .unwrap()
          .iter()
          .find(|part| part["properties"]["revision"].is_object())
          .unwrap();
        assert_eq!(metadata["properties"]["revision"]["type"], "integer");
        assert_eq!(metadata["properties"]["revision"]["minimum"], 0);
        for field in bot_fields {
          assert!(metadata["required"].as_array().unwrap().contains(&serde_json::json!(field)));
        }
      }
    }
    let delete = &document["paths"]["/api/v1/bots/{id}"]["delete"]["responses"];
    assert!(delete["204"].is_object() && delete["409"].is_object());
    let response = app
      .clone()
      .oneshot(Request::builder().uri("/api/v1/docs").body(Body::empty()).unwrap())
      .await
      .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers()["content-type"].to_str().unwrap().contains("text/html"));
    let html = String::from_utf8(to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(html.contains("Scalar"));
    assert!(html.contains("/api/v1/user"));
    for token in [None, Some("Bearer forged-token")] {
      let mut request = Request::builder().uri("/api/v1/user");
      if let Some(token) = token {
        request = request.header("authorization", token);
      }
      let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
      assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    for path in ["/api/user", "/api/bots", "/api/data/bootstrap", "/openapi.json", "/docs"] {
      let response = app
        .clone()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
  }

  #[tokio::test]
  async fn documentation_lists_every_routine_route_and_schema() {
    let response = router()
      .await
      .oneshot(Request::builder().uri("/api/v1/openapi.json").body(Body::empty()).unwrap())
      .await
      .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    let listed = |path: &str, method: &str| document["paths"][path][method].is_object();
    let routes = [
      ("/api/v1/bots/{id}/routines", "get"),
      ("/api/v1/bots/{id}/routines", "post"),
      ("/api/v1/routines/{id}", "get"),
      ("/api/v1/routines/{id}", "put"),
      ("/api/v1/routines/{id}", "delete"),
      ("/api/v1/routines/{id}/runs", "get"),
      ("/api/v1/routines/{id}/runs", "post"),
    ];
    let schemas = ["Routine", "CreateRoutine", "SaveRoutine", "RunRoutine", "RoutineRun"];
    assert!(routes.iter().all(|(path, method)| listed(path, method)), "{routes:?}");
    assert!(
      schemas.iter().all(|schema| document["components"]["schemas"][schema].is_object()),
      "{schemas:?}"
    );
  }

  #[tokio::test]
  async fn documentation_lists_the_space_runs_route_and_its_schemas() {
    let response = router()
      .await
      .oneshot(Request::builder().uri("/api/v1/openapi.json").body(Body::empty()).unwrap())
      .await
      .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    let runs = &document["paths"]["/api/v1/spaces/{id}/runs"]["get"];
    let parameters: Vec<&str> = runs["parameters"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|p| p["name"].as_str())
      .collect();
    assert_eq!(parameters, ["id", "filter", "status"]);
    let schemas = ["RunActivity", "RunTrigger", "SpaceChange"];
    assert!(
      schemas.iter().all(|schema| document["components"]["schemas"][schema].is_object()),
      "{schemas:?}"
    );
  }

  #[tokio::test]
  async fn documentation_lists_every_sign_in_route_and_schema() {
    let response = router()
      .await
      .oneshot(Request::builder().uri("/api/v1/openapi.json").body(Body::empty()).unwrap())
      .await
      .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    let listed = |path: &str, method: &str| document["paths"][path][method].is_object();
    let routes = [
      ("/api/v1/me/model-sign-ins", "post"),
      ("/api/v1/me/model-sign-ins/{id}", "get"),
      ("/api/v1/me/model-sign-ins/{id}", "delete"),
      ("/api/v1/me/model-sign-ins/{id}/finish", "post"),
    ];
    let schemas = [
      "StartModelSignIn",
      "SignInMode",
      "ModelSignIn",
      "FinishModelSignIn",
      "ModelSignInState",
      "SignInProvider",
    ];
    assert!(routes.iter().all(|(path, method)| listed(path, method)), "{routes:?}");
    assert!(
      schemas.iter().all(|schema| document["components"]["schemas"][schema].is_object()),
      "{schemas:?}"
    );
  }
}
