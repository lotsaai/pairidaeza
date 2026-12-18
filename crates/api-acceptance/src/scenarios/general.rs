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
  Scenario {
    name: "general-language-late",
    seeded: true,
    run: |api| Box::pin(language_late(api)),
  },
];

const CHOSEN_NAME: &str = "Settings Name Tester";

const KEY_NAME: &str = "General key journey";

pub(super) async fn open_general(api: &mut Api) -> Result<Vec<ApiKey>> {
  Session::open(api).await?;
  api.get::<Vec<String>>("/api/v1/me/trusted-sites").await?;
  let keys = api.get::<Vec<ApiKey>>("/api/v1/me/api-keys").await?;
  api.get::<Vec<McpClient>>("/api/v1/me/mcp-clients").await?;
  Ok(keys)
}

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

async fn language_late(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  for language in ["de", "fr", "en"] {
    api
      .write(Method::PATCH, "/api/v1/me/preferences", Some(&json!({ "language": language })))
      .await?;
  }
  Ok(())
}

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

async fn export(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  api.write::<Value>(Method::POST, "/api/v1/me/export-token", None).await.map(drop)
}
