//! The journey of `app/src/features/voice/voice.test.tsx`: Settings > Voice against the voice routes. The test stack has no speech
//! provider, so the journey connects a self-hosted server nobody answers at, which the server refuses; it turns automatic call
//! language on and back off, so the test user keeps nothing of it.

use protocol::{VoiceCatalogEntry, VoiceCredential, VoiceStatus};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Scenario, settings_session};
use crate::{Result, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "voice-settings",
  seeded: true,
  run: |api| Box::pin(settings(api)),
}];

/// The address the journey connects to: nothing listens there.
const UNREACHABLE: &str = "http://127.0.0.1:9/v1";

async fn settings(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  api.get::<Vec<VoiceCatalogEntry>>("/api/v1/voice/catalog").await?;
  api.get::<Vec<VoiceCredential>>("/api/v1/me/voice/credentials").await?;
  api.get::<VoiceStatus>("/api/v1/me/voice/status").await?;
  let connect = json!({ "apiKey": "", "baseUrl": UNREACHABLE, "sttBaseUrl": "", "sttApiKey": "" });
  api
    .refused_write(Method::PUT, "/api/v1/me/voice/providers/openai-compatible", Some(&connect), 400)
    .await?;
  for on in [true, false] {
    api
      .write::<Value>(Method::PATCH, "/api/v1/me/preferences", Some(&json!({ "callAutoLanguage": on })))
      .await?;
  }
  Ok(())
}
