use protocol::{ExportToken, MemoryConfig, MemoryDocument, MemoryProvider, Organization, SaveMemoryDocument};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Scenario, settings_session};
use crate::{
  Result,
  journeys::{decode, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "memory-shared",
    seeded: true,
    run: |api| Box::pin(shared(api)),
  },
  Scenario {
    name: "memory-provider",
    seeded: true,
    run: |api| Box::pin(provider(api)),
  },
  Scenario {
    name: "memory-scope-refused",
    seeded: true,
    run: |api| Box::pin(scope_refused(api)),
  },
  Scenario {
    name: "memory-conflict",
    seeded: true,
    run: |api| Box::pin(conflict(api)),
  },
];

const PROVIDER: &str = "/api/v1/me/memory/provider";

const SEEDED: &str = "# Memory\n\nThe team ships on Fridays.\n";

async fn open_memory(api: &mut Api) -> Result<String> {
  let session = settings_session(api).await?;
  let orgs: Vec<Organization> = api.get("/api/v1/orgs").await?;
  for space in orgs.iter().flat_map(|org| &org.spaces) {
    api
      .get::<Vec<MemoryDocument>>(&format!("/api/v1/spaces/{}/memory", space.id))
      .await?;
  }
  api.get::<Option<MemoryConfig>>(PROVIDER).await?;
  api.get::<Vec<MemoryProvider>>("/api/v1/memory/providers").await?;
  Ok(session.space)
}

async fn save(api: &mut Api, path: &str, content: &str, revision: i64) -> Result<MemoryDocument> {
  let request = SaveMemoryDocument {
    content: content.to_owned(),
    expected_revision: Some(revision),
  };
  decode(path, &api.write(Method::PUT, path, Some(&request)).await?)
}

async fn shared(api: &mut Api) -> Result<()> {
  let space = open_memory(api).await?;
  let memory = format!("/api/v1/spaces/{space}/memory");
  let docs: Vec<MemoryDocument> = api.get(&memory).await?;
  let index = docs
    .into_iter()
    .find(|doc| doc.path == "MEMORY.md")
    .ok_or_else(|| no_such("memory document", "MEMORY.md"))?;
  let path = format!("{memory}/{}", index.id);
  let saved = save(api, &path, "# Memory\n\nThe team ships on Thursdays.\n", index.revision).await?;
  let token = format!("{path}/download-token");
  decode::<ExportToken>(&token, &api.write::<Value>(Method::POST, &token, None).await?)?;
  save(api, &path, SEEDED, saved.revision).await.map(drop)
}

fn connection() -> Value {
  json!({
    "provider": "supermemory", "settings": { "mode": "cloud" }, "credentials": { "apiKey": "sm_journey-key" },
    "defaultMemoryScope": "isolated",
  })
}

async fn provider(api: &mut Api) -> Result<()> {
  open_memory(api).await?;
  decode::<MemoryConfig>(PROVIDER, &api.write(Method::PUT, PROVIDER, Some(&connection())).await?)?;
  let scope = format!("{PROVIDER}/scope");
  decode::<MemoryConfig>(
    &scope,
    &api
      .write(Method::PUT, &scope, Some(&json!({ "defaultMemoryScope": "shared" })))
      .await?,
  )?;
  api.write::<Value>(Method::DELETE, PROVIDER, None).await.map(drop)
}

async fn scope_refused(api: &mut Api) -> Result<()> {
  open_memory(api).await?;
  decode::<MemoryConfig>(PROVIDER, &api.write(Method::PUT, PROVIDER, Some(&connection())).await?)?;
  open_memory(api).await?;
  api.write::<Value>(Method::DELETE, PROVIDER, None).await?;
  let scope = format!("{PROVIDER}/scope");
  api
    .refused_write(Method::PUT, &scope, Some(&json!({ "defaultMemoryScope": "shared" })), 404)
    .await
    .map(drop)
}

/// The seeded space whose memory the conflict saves, its own.
const NOTEBOOK: &str = "019b0a00-0000-7000-8000-000000000304";

async fn notebook_index(api: &mut Api, memory: &str) -> Result<MemoryDocument> {
  let docs: Vec<MemoryDocument> = api.get(memory).await?;
  docs
    .into_iter()
    .find(|doc| doc.path == "MEMORY.md")
    .ok_or_else(|| no_such("memory document", "MEMORY.md"))
}

async fn conflict(api: &mut Api) -> Result<()> {
  open_memory(api).await?;
  let memory = format!("/api/v1/spaces/{NOTEBOOK}/memory");
  let index = notebook_index(api, &memory).await?;
  let path = format!("{memory}/{}", index.id);
  save(api, &path, "# Notebook\n\nStand-up moves to nine.\n", index.revision).await?;
  let here = SaveMemoryDocument {
    content: "# Notebook\n\nStand-up moves to eleven.\n".to_owned(),
    expected_revision: Some(index.revision),
  };
  api.refused_write(Method::PUT, &path, Some(&here), 409).await?;
  let current = notebook_index(api, &memory).await?;
  save(api, &path, &here.content, current.revision).await.map(drop)
}
