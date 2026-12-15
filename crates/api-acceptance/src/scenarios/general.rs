//! The journeys of `app/src/features/preferences/general.test.tsx`: Settings > General against the account routes.

use protocol::{ApiKey, McpClient, Preferences, Profile};
use reqwest::Method;
use serde_json::{Value, json};

use super::Scenario;
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "general-account-name",
    seeded: true,
    run: |api| Box::pin(account_name(api)),
  },
  Scenario {
    name: "general-preferences",
    seeded: true,
    run: |api| Box::pin(preferences(api)),
  },
  Scenario {
    name: "general-api-key",
    seeded: true,
    run: |api| Box::pin(api_key(api)),
  },
  Scenario {
    name: "general-export",
    seeded: true,
    run: |api| Box::pin(export(api)),
  },
];

/// The name the account test gives the test user, and gives back.
const CHOSEN_NAME: &str = "Settings Name Tester";

/// The key the API key test makes and deletes.
const KEY_NAME: &str = "General key journey";

/// Opening Settings at General reads the lists its groups show, in the order the page draws them.
pub(super) async fn open_general(api: &mut Api) -> Result<Vec<ApiKey>> {
  Session::open(api).await?;
  api.get::<Vec<String>>("/api/v1/me/trusted-sites").await?;
  let keys = api.get::<Vec<ApiKey>>("/api/v1/me/api-keys").await?;
  api.get::<Vec<McpClient>>("/api/v1/me/mcp-clients").await?;
  Ok(keys)
}

/// Edit, a new name, Save; then the name it had, so other tests see the test user as before.
async fn account_name(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  let before: Profile = api.get("/api/v1/me/profile").await?;
  api
    .write(Method::PUT, "/api/v1/me/profile", Some(&json!({ "name": CHOSEN_NAME })))
    .await?;
  let after: Profile = api.get("/api/v1/me/profile").await?;
  if after.name != CHOSEN_NAME {
    return Err(no_such("saved name", CHOSEN_NAME));
  }
  api
    .write(Method::PUT, "/api/v1/me/profile", Some(&json!({ "name": before.name })))
    .await
    .map(drop)
}

/// Language (Deutsch), Load web images automatically and Stream replies are changed, then each is set back as the test does it,
/// one save per control.
async fn preferences(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  let before: Preferences = api.get("/api/v1/me/preferences").await?;
  for patch in [
    json!({ "language": "de" }),
    json!({ "loadWebImages": !before.load_web_images }),
    json!({ "streamReplies": !before.stream_replies }),
    json!({ "language": before.language }),
    json!({ "loadWebImages": before.load_web_images }),
    json!({ "streamReplies": before.stream_replies }),
  ] {
    api.write(Method::PATCH, "/api/v1/me/preferences", Some(&patch)).await?;
  }
  Ok(())
}

/// Create key with a name, then Delete it from its row's confirmation.
async fn api_key(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  api
    .write(Method::POST, "/api/v1/me/api-keys", Some(&json!({ "name": KEY_NAME })))
    .await?;
  let keys: Vec<ApiKey> = api.get("/api/v1/me/api-keys").await?;
  let key = keys
    .iter()
    .find(|key| key.name == KEY_NAME)
    .ok_or_else(|| no_such("listed key", KEY_NAME))?;
  let path = format!("/api/v1/me/api-keys/{}", key.id);
  api.write::<Value>(Method::DELETE, &path, None).await?;
  api.get::<Vec<ApiKey>>("/api/v1/me/api-keys").await.map(drop)
}

/// Export asks for a one-time token; the browser downloads the archive with it, outside the app's requests.
async fn export(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  api.write::<Value>(Method::POST, "/api/v1/me/export-token", None).await.map(drop)
}
