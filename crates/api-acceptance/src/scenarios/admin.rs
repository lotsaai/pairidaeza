use reqwest::Method;
use serde_json::{Value, json};

use super::Scenario;
use crate::{Result, journeys::Session, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "admin-deployment-model",
  seeded: true,
  run: |api| Box::pin(deployment_model(api)),
}];

const DEPLOYMENT: &str = "/api/v1/admin/deployment-model";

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
