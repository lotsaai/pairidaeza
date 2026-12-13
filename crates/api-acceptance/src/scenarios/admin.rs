//! The journeys of `app/src/features/admin/admin.test.tsx`.

use reqwest::Method;
use serde_json::{Value, json};

use super::Scenario;
use crate::{Result, journeys::Session, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "admin-deployment-model",
  seeded: true,
  run: |api| Box::pin(deployment_model(api)),
}];

/// The deployment's default model (`loadDeployment`, `saveDeployment`).
const DEPLOYMENT: &str = "/api/v1/admin/deployment-model";

/// Opens `/admin`, then Server defaults; the test user is the test stack's admin. Sets OpenAI's model with a key, then goes back to
/// Default, which removes it and its key, so later scenarios run on their own models.
async fn deployment_model(api: &mut Api) -> Result<()> {
  Session::open(api).await?;
  for _ in ["admin", "defaults"] {
    api.get::<Value>(DEPLOYMENT).await?;
  }
  for body in [
    json!({ "provider": "openai", "modelId": "chat-latest", "apiKey": "fake-deployment-key" }),
    json!({ "provider": null }),
  ] {
    api.write(Method::PUT, DEPLOYMENT, Some(&body)).await?;
    api.get::<Value>("/api/v1/me/models").await?;
  }
  Ok(())
}
