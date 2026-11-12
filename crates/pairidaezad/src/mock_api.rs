//! Authenticated fixture documents, separate from the real API.

use crate::{
  Claims, Decoder, Result,
  api::{AccessClaims, Api},
};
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
use protocol::{Bootstrap, Document, DocumentPatch};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::RwLock;

type Documents = BTreeMap<String, Document>;
type Owners = BTreeMap<(String, String), Documents>;

#[derive(Clone)]
pub(crate) struct MockApi {
  identity: Api,
  fixtures: Arc<Documents>,
  owners: Arc<RwLock<Owners>>,
}

impl FromRef<MockApi> for Decoder<AccessClaims> {
  fn from_ref(state: &MockApi) -> Self {
    Arc::clone(&state.identity.decoder)
  }
}

impl MockApi {
  pub(crate) fn new(identity: Api) -> Result<Self> {
    Ok(Self {
      identity,
      fixtures: Arc::new(Self::fixtures()?),
      owners: Arc::new(RwLock::new(BTreeMap::new())),
    })
  }

  pub(crate) fn router(self) -> Router {
    Router::new()
      .route("/api/data/bootstrap", get(Self::bootstrap))
      .route("/api/data/documents/{namespace}", patch(Self::update_document))
      .with_state(self)
  }

  async fn bootstrap(
    State(api): State<Self>,
    Claims { claims, .. }: Claims<AccessClaims>,
    TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
  ) -> Result<Json<Bootstrap>> {
    Ok(Json(api.snapshot(claims, bearer.token()).await?))
  }

  async fn snapshot(&self, subject: AccessClaims, token: &str) -> Result<Bootstrap> {
    let user = self.identity.user(&subject, token).await?;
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

  async fn update_document(
    State(api): State<Self>,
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
      .any(|key| !document.state.contains_key(key) || (namespace == "workspace" && (key == "account" || key == "bots")))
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
}

#[cfg(test)]
mod tests;
