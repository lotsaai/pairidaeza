//! The journeys of `app/src/features/memory/memory.test.tsx`: Settings > Memory against the shared memory and memory provider routes.
//! Each puts back what it changed, so the test user's memory and connection are left as they were.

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
];

/// The account's memory provider.
const PROVIDER: &str = "/api/v1/me/memory/provider";

/// What the test seed's Chief of Staff remembered in the default space (`.mise/lib/seed-test-memory.json`).
const SEEDED: &str = "# Memory\n\nThe team ships on Fridays.\n";

/// Opening Settings at Memory reads each space's shared memory for its card (`SharedNotesSpaceRow`, one per space the person is in),
/// the account's connection and the providers. Answers the default space.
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

/// Saves `content` over the document at `path` from `revision`.
async fn save(api: &mut Api, path: &str, content: &str, revision: i64) -> Result<MemoryDocument> {
  let request = SaveMemoryDocument {
    content: content.to_owned(),
    expected_revision: Some(revision),
  };
  decode(path, &api.write(Method::PUT, path, Some(&request)).await?)
}

/// Opens the default space's card and its main memory, saves a new text, downloads it, and saves the seed's text back.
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

/// Connects Supermemory Cloud with a key, makes new bots share memory, and disconnects from the confirmation.
async fn provider(api: &mut Api) -> Result<()> {
  open_memory(api).await?;
  let connection = json!({
    "provider": "supermemory", "settings": { "mode": "cloud" }, "credentials": { "apiKey": "sm_journey-key" },
    "defaultMemoryScope": "isolated",
  });
  decode::<MemoryConfig>(PROVIDER, &api.write(Method::PUT, PROVIDER, Some(&connection)).await?)?;
  let scope = format!("{PROVIDER}/scope");
  decode::<MemoryConfig>(
    &scope,
    &api
      .write(Method::PUT, &scope, Some(&json!({ "defaultMemoryScope": "shared" })))
      .await?,
  )?;
  api.write::<Value>(Method::DELETE, PROVIDER, None).await.map(drop)
}
