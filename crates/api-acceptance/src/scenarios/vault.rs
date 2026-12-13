//! The journeys of `app/src/features/vault/vault.test.tsx`: Settings > Vault against the vault routes. Each removes what it saved,
//! so the test user's vault is left as it was. The CSV import runs live in `vault-import.headless.test.tsx`, which no recording
//! replays.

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
];

/// The account vault's items.
const ITEMS: &str = "/api/v1/me/vault/items";

/// Opening Settings at Vault reads the account vault's items.
async fn open_vault(api: &mut Api) -> Result<Vec<VaultItem>> {
  settings_session(api).await?;
  api.get(ITEMS).await
}

/// Saves `body` from the editor, then reads the list again, as the page does after a save.
async fn save(api: &mut Api, body: &Value) -> Result<VaultItem> {
  let saved = decode(ITEMS, &api.write(Method::PUT, ITEMS, Some(body)).await?)?;
  api.get::<Vec<VaultItem>>(ITEMS).await?;
  Ok(saved)
}

/// Shows the value of the item `name`.
async fn reveal(api: &mut Api, name: &str) -> Result<VaultValue> {
  let path = format!("{ITEMS}/{name}/reveal");
  decode(&path, &api.write::<Value>(Method::POST, &path, None).await?)
}

/// Removes the item `name` from its confirmation, then reads the list again.
async fn remove(api: &mut Api, name: &str) -> Result<()> {
  api.write::<Value>(Method::DELETE, &format!("{ITEMS}/{name}"), None).await?;
  api.get::<Vec<VaultItem>>(ITEMS).await.map(drop)
}

/// New > Login with a pasted sign-in page, a username and a password; opens it, shows the password, and removes it.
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

/// New > Variable named journey-token with a value; adds a note without changing the value, shows the value, and removes it.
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
