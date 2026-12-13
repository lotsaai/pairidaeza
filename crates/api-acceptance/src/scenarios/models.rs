//! The journeys of `app/src/features/models/models.test.tsx`.

use protocol::{ListedModel, ModelRoleChoices, ThinkingLevel};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Scenario, settings_session};
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "models-ollama-cloud",
    seeded: true,
    run: |api| Box::pin(ollama_cloud(api)),
  },
  Scenario {
    name: "models-thinking-pill",
    seeded: true,
    run: |api| Box::pin(thinking_pill(api)),
  },
  Scenario {
    name: "models-organization-row",
    seeded: true,
    run: |api| Box::pin(organization_row(api)),
  },
];

/// The main model's saves (`saveRole`).
const MAIN: &str = "/api/v1/me/models/main";

/// The probe of an OpenAI-compatible endpoint's models (`discoverModels`).
const PROBE: &str = "/api/v1/models/probe";

/// The Ollama Cloud endpoint the Add provider list offers.
const OLLAMA: &str = "https://ollama.com/v1";

/// Adds Ollama Cloud with a model id and a key (`connectKey`), opens it, then disconnects it. Choosing the endpoint looks for its
/// models without a key, and opening the saved connection with its saved key (`discoverModels`); Ollama lists them either way.
async fn ollama_cloud(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  api.write(Method::POST, PROBE, Some(&json!({ "baseUrl": OLLAMA }))).await?;
  let id = Uuid::now_v7().to_string();
  let path = format!("/api/v1/me/credentials/{id}");
  let connection = json!({
    "provider": "openai-compatible",
    "label": "Ollama Cloud",
    "baseUrl": OLLAMA,
    "apiKey": "fake-ollama-key",
    "settings": {
      "id": id,
      "provider": "openai-compatible",
      "label": "Ollama Cloud",
      "hasKey": true,
      "authKind": "openai_compatible",
      "modelId": "model-a",
      "baseUrl": OLLAMA,
      "endpointName": "Ollama Cloud",
      "apiProtocol": "chat-completions",
      "enabledModelIds": ["model-a"],
    },
  });
  api.write(Method::PUT, &path, Some(&connection)).await?;
  api
    .write(Method::POST, PROBE, Some(&json!({ "baseUrl": OLLAMA, "credentialId": id })))
    .await?;
  api.write::<Value>(Method::DELETE, &path, None).await.map(drop)
}

/// The model the models test adds as the main model's fallback, from what the seeded main model's provider lists: one that thinks at
/// medium and high. The main model is the test model itself, so the fallback is another.
const THINKING_MODEL: &str = "minimax-m3";

/// What the seeded main model's provider lists (the model picker reads it), the seeded connection, and the main role.
pub(super) async fn listed_models(api: &mut Api, session: &Session) -> Result<(Vec<ListedModel>, String, ModelRoleChoices)> {
  let main = session.account.roles.main.clone();
  let connection = main
    .primary
    .as_ref()
    .and_then(|primary| primary.credential_id.clone())
    .ok_or_else(|| no_such("connection", "the seeded main model's"))?;
  let listed: Vec<ListedModel> = api.get(&format!("/api/v1/me/models/{connection}/models")).await?;
  Ok((listed, connection, main))
}

/// [`THINKING_MODEL`] as the seeded main model's provider lists it, the seeded connection, and the main role.
async fn thinking_model(api: &mut Api, session: &Session) -> Result<(ListedModel, String, ModelRoleChoices)> {
  let (listed, connection, main) = listed_models(api, session).await?;
  let model = listed
    .into_iter()
    .find(|model| {
      model.id == THINKING_MODEL
        && model
          .facts
          .as_ref()
          .and_then(|facts| facts.thinking_levels.as_ref())
          .is_some_and(|levels| levels.contains(&ThinkingLevel::Medium) && levels.contains(&ThinkingLevel::High))
    })
    .ok_or_else(|| no_such("listed model that thinks at medium and high", THINKING_MODEL))?;
  Ok((model, connection, main))
}

/// The main model's own choice as the model picker sends it: provider, model and connection.
pub(super) fn picked(main: &ModelRoleChoices) -> Result<Value> {
  let primary = main.primary.as_ref().ok_or_else(|| no_such("main model", "seeded"))?;
  Ok(json!({ "provider": primary.provider, "modelId": primary.model_id, "credentialId": primary.credential_id }))
}

/// Adds [`THINKING_MODEL`] as the main model's fallback and picks High from its thinking pill, makes the test model the approval model,
/// then removes both.
async fn thinking_pill(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let (model, connection, main) = thinking_model(api, &session).await?;
  let provider = main.primary.as_ref().map(|primary| primary.provider.clone()).unwrap_or_default();
  let fallback = json!({ "provider": provider, "modelId": model.id, "credentialId": connection });
  let high = json!({ "provider": provider, "modelId": model.id, "credentialId": connection, "thinkingLevel": "high" });
  for backups in [json!([fallback.clone()]), json!([high])] {
    api
      .write(Method::PUT, MAIN, Some(&json!({ "primary": main.primary, "backups": backups })))
      .await?;
  }
  api
    .write(
      Method::PUT,
      "/api/v1/me/models/approval",
      Some(&json!({ "primary": picked(&main)?, "backups": [] })),
    )
    .await?;
  api
    .write(Method::PUT, MAIN, Some(&json!({ "primary": main.primary, "backups": [] })))
    .await?;
  api
    .write(
      Method::PUT,
      "/api/v1/me/models/approval",
      Some(&json!({ "primary": null, "backups": [] })),
    )
    .await?;
  Ok(())
}

/// Adds an organization model (Organization > Models), picks it as the main model, then removes it from the main model's list.
async fn organization_row(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let path = format!("/api/v1/organizations/{}/models", session.org);
  api.get::<Value>(&path).await?;
  let added = json!({ "label": "Team Sonnet", "provider": "anthropic", "modelId": "claude-sonnet-5-5", "apiKey": "fake-organization-key" });
  api.write(Method::POST, &path, Some(&added)).await?;
  let models: Value = api.get(&path).await?;
  let id = models["connections"][0]["id"].clone();
  for selected in [id, Value::Null] {
    api
      .write(Method::PUT, &format!("{path}/selected"), Some(&json!({ "id": selected })))
      .await?;
    api.get::<Value>(&path).await?;
  }
  Ok(())
}
