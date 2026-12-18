use protocol::{VaultItem, VaultValue};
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
    name: "vault-login",
    seeded: true,
    run: |api| Box::pin(login(api)),
  },
  Scenario {
    name: "vault-variable",
    seeded: true,
    run: |api| Box::pin(variable(api)),
  },
  Scenario {
    name: "vault-variable-taken",
    seeded: true,
    run: |api| Box::pin(variable_taken(api)),
  },
];

const ITEMS: &str = "/api/v1/me/vault/items";

async fn open_vault(api: &mut Api) -> Result<Vec<VaultItem>> {
  settings_session(api).await?;
  api.get(ITEMS).await
}

async fn save(api: &mut Api, body: &Value) -> Result<VaultItem> {
  let saved = decode(ITEMS, &api.write(Method::PUT, ITEMS, Some(body)).await?)?;
  api.get::<Vec<VaultItem>>(ITEMS).await?;
  Ok(saved)
}

async fn reveal(api: &mut Api, name: &str) -> Result<VaultValue> {
  let path = format!("{ITEMS}/{name}/reveal");
  decode(&path, &api.write::<Value>(Method::POST, &path, None).await?)
}

async fn remove(api: &mut Api, name: &str) -> Result<()> {
  api.write::<Value>(Method::DELETE, &format!("{ITEMS}/{name}"), None).await?;
  api.get::<Vec<VaultItem>>(ITEMS).await.map(drop)
}

async fn login(api: &mut Api) -> Result<()> {
  open_vault(api).await?;
  let saved = save(
    api,
    &json!({
      "destination": { "origin": "https://login-journey.example.com/sign-in", "auth": { "type": "login" } },
      "value": { "fields": [
        { "label": "Username", "value": "ada", "hidden": false },
        { "label": "Password", "value": "correct horse", "hidden": true },
      ] },
    }),
  )
  .await?;
  if !matches!(reveal(api, &saved.name).await?, VaultValue::Login(_)) {
    return Err(no_such("revealed login", &saved.name));
  }
  remove(api, &saved.name).await
}

async fn variable(api: &mut Api) -> Result<()> {
  open_vault(api).await?;
  let destination = json!({ "name": "journey-token", "origin": "", "auth": { "type": "command" } });
  let saved = save(api, &json!({ "destination": destination, "value": { "value": "t0ken-value" } })).await?;
  save(api, &json!({ "destination": destination, "note": "For deploys" })).await?;
  if !matches!(reveal(api, &saved.name).await?, VaultValue::Text(_)) {
    return Err(no_such("revealed value", &saved.name));
  }
  remove(api, &saved.name).await
}

async fn variable_taken(api: &mut Api) -> Result<()> {
  open_vault(api).await?;
  let variable = json!({
    "destination": { "name": "deploy_key", "origin": "", "auth": { "type": "command" } },
    "value": { "value": "fresh-value" },
  });
  api.refused_write(Method::PUT, ITEMS, Some(&variable), 400).await?;
  remove(api, "deploy-key").await?;
  save(api, &variable).await.map(drop)
}
