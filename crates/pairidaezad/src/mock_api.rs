//! Fixture-backed document state. No authentication or durable bot operations.

use crate::Result;
use axum::http::StatusCode;
use serde_json::{Map, Value};
use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::RwLock;

/// Mock fixture document, not a durable domain record.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub(crate) struct MockDocument {
  pub(crate) revision: u64,
  #[schema(value_type = Object)]
  pub(crate) state: Map<String, Value>,
}

/// Changes to fields owned by the mock fixture store.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MockDocumentPatch {
  pub(crate) revision: u64,
  #[schema(value_type = Object)]
  pub(crate) changes: Map<String, Value>,
}

type Documents = BTreeMap<String, MockDocument>;
type Owners = BTreeMap<(String, String), Documents>;
pub(crate) type MockSnapshot = Documents;

#[derive(Clone)]
pub(crate) struct MockDocuments {
  fixtures: Arc<Documents>,
  owners: Arc<RwLock<Owners>>,
}

impl MockDocuments {
  pub(crate) fn new() -> Result<Self> {
    Ok(Self {
      fixtures: Arc::new(Self::fixtures()?),
      owners: Arc::new(RwLock::new(BTreeMap::new())),
    })
  }

  pub(crate) async fn snapshot(&self, issuer: String, subject: String) -> Documents {
    self
      .owners
      .write()
      .await
      .entry((issuer, subject))
      .or_insert_with(|| (*self.fixtures).clone())
      .clone()
  }

  pub(crate) async fn update(
    &self,
    issuer: String,
    subject: String,
    namespace: &str,
    patch: MockDocumentPatch,
  ) -> std::result::Result<MockDocument, (StatusCode, Option<MockDocument>)> {
    let mut owners = self.owners.write().await;
    let documents = owners.entry((issuer, subject)).or_insert_with(|| (*self.fixtures).clone());
    let Some(document) = documents.get_mut(namespace) else {
      return Err((StatusCode::NOT_FOUND, None));
    };
    if patch
      .changes
      .keys()
      .any(|key| !document.state.contains_key(key) || (namespace == "workspace" && matches!(key.as_str(), "account" | "bots" | "spaces")))
    {
      return Err((StatusCode::BAD_REQUEST, None));
    }
    if document.revision != patch.revision {
      return Err((StatusCode::CONFLICT, Some(document.clone())));
    }
    if !patch.changes.is_empty() {
      let Some(revision) = document.revision.checked_add(1) else {
        return Err((StatusCode::CONFLICT, None));
      };
      document.state.extend(patch.changes);
      document.revision = revision;
    }
    Ok(document.clone())
  }

  pub(crate) fn fixtures() -> Result<Documents> {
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
      documents.insert(name.into(), MockDocument { revision: 0, state });
    }
    Ok(documents)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn protected_fields_cannot_be_patched_and_owners_are_isolated() {
    let documents = MockDocuments::new().unwrap();
    for field in ["account", "bots", "spaces"] {
      let changes = serde_json::Map::from_iter([(field.to_owned(), serde_json::json!([]))]);
      let result = documents
        .update(
          "issuer".into(),
          "alice".into(),
          "workspace",
          MockDocumentPatch { revision: 0, changes },
        )
        .await;
      assert!(matches!(result, Err((StatusCode::BAD_REQUEST, None))));
    }
    let changes = serde_json::Map::from_iter([("appearance".into(), serde_json::json!("dark"))]);
    documents
      .update(
        "issuer".into(),
        "alice".into(),
        "workspace",
        MockDocumentPatch { revision: 0, changes },
      )
      .await
      .unwrap();
    let alice = documents.snapshot("issuer".into(), "alice".into()).await;
    let bob = documents.snapshot("issuer".into(), "bob".into()).await;
    assert_eq!(alice["workspace"].state["appearance"], "dark");
    assert_eq!(bob["workspace"].revision, 0);
    assert_ne!(bob["workspace"].state["appearance"], "dark");
  }
}
