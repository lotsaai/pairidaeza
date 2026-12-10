//! The journeys of `app/src/features/models/models.test.tsx`.

use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

use super::Scenario;
use crate::{Result, journeys::Session, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "models-ollama-cloud",
  seeded: true,
  run: |api| Box::pin(ollama_cloud(api)),
}];

/// The Ollama Cloud endpoint the Add provider list offers.
const OLLAMA: &str = "https://ollama.com/v1";

/// Adds Ollama Cloud with a model id and a key (`connectKey`), opens it, then disconnects it. Choosing the endpoint and opening the saved
/// connection each look for its models (`discoverModels`).
async fn ollama_cloud(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let probe = |session: &Session| -> Result<Value> { Ok(json!({ "probeModels": session.field("models", "probeAnswer")? })) };
  let changes = probe(&session)?;
  session.save_document(api, "models", changes).await?;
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
  let changes = probe(&session)?;
  session.save_document(api, "models", changes).await?;
  api.write::<Value>(Method::DELETE, &path, None).await.map(drop)
}
