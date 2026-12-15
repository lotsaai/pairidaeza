//! The journeys of `app/src/features/models/models.test.tsx`.

use protocol::{CreateRoutine, ListedModel, ModelRoleChoices, ModelSelection, Routine, ThinkingLevel};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Scenario, general::open_general, settings_session};
use crate::{
  Result,
  journeys::{ROUTINE_TIME_ZONE, Session, decode, delete_routine, no_such, open_routines, routine_history},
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
  Scenario {
    name: "models-bot-pick",
    seeded: true,
    run: |api| Box::pin(bot_pick(api)),
  },
  Scenario {
    name: "models-composer-pick",
    seeded: true,
    run: |api| Box::pin(composer_pick(api)),
  },
  Scenario {
    name: "models-choose-model",
    seeded: true,
    run: |api| Box::pin(super::open_chat(api, "Model chooser")),
  },
  Scenario {
    name: "models-routine-pick",
    seeded: true,
    run: |api| Box::pin(routine_pick(api)),
  },
  Scenario {
    name: "models-onboarding",
    seeded: true,
    run: |api| Box::pin(onboarding(api)),
  },
];

/// A model the seeded main model's provider lists that offers no thinking level but off, so a bot on it shows no Thinking row.
const NO_THINKING_MODEL: &str = "kimi-k2.6";

/// `model` of the seeded main model's provider, as the bot model picker saves it: the provider's only connection is not named.
fn selection(main: &ModelRoleChoices, model: &str) -> Result<ModelSelection> {
  let primary = main.primary.as_ref().ok_or_else(|| no_such("main model", "seeded"))?;
  Ok(ModelSelection {
    provider: primary.provider.clone(),
    id: model.to_owned(),
    credential_id: None,
  })
}

/// In the bot panel: picks [`NO_THINKING_MODEL`], then [`THINKING_MODEL`], which starts on its own default level, then High from its
/// Thinking row. Each pick saves the bot's model and thinking level.
async fn bot_pick(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Model picker").await?;
  let id = session.bot("Model picker")?.id.clone();
  let main = session.account.roles.main.clone();
  for model in [NO_THINKING_MODEL, THINKING_MODEL] {
    let picked = selection(&main, model)?;
    session
      .edit_bot(api, &id, |d| {
        d.model = Some(picked);
        d.thinking_level = None;
      })
      .await?;
  }
  session.edit_bot(api, &id, |d| d.thinking_level = Some(ThinkingLevel::High)).await
}

/// Turns on Model picker in chat (Settings > General), picks [`THINKING_MODEL`] beside Send in the bot's chat and High from the panel
/// beside the list, then turns the preference off again so other tests start without it.
async fn composer_pick(api: &mut Api) -> Result<()> {
  open_general(api).await?;
  let preferences = "/api/v1/me/preferences";
  api
    .write(Method::PATCH, preferences, Some(&json!({ "composerModelPicker": true })))
    .await?;
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Composer pick").await?;
  let id = session.bot("Composer pick")?.id.clone();
  let picked = selection(&session.account.roles.main.clone(), THINKING_MODEL)?;
  session
    .edit_bot(api, &id, |d| {
      d.model = Some(picked);
      d.thinking_level = None;
    })
    .await?;
  session.edit_bot(api, &id, |d| d.thinking_level = Some(ThinkingLevel::High)).await?;
  open_general(api).await?;
  api
    .write(Method::PATCH, preferences, Some(&json!({ "composerModelPicker": false })))
    .await
    .map(drop)
}

/// The main model's saves (`saveRole`).
const MAIN: &str = "/api/v1/me/models/main";

/// The probe of an OpenAI-compatible endpoint's models (`discoverModels`).
const PROBE: &str = "/api/v1/models/probe";

/// The Ollama Cloud endpoint the Add provider list offers.
const OLLAMA: &str = "https://ollama.com/v1";

/// Adds Ollama Cloud with a model id and a key (`connectKey`), opens it, then disconnects it. Choosing the endpoint looks for its
/// models without a key, and opening the saved connection with its saved key (`discoverModels`); Ollama lists them either way.
async fn ollama_cloud(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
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
  // The save reads the account again before it confirms (`connectKey`, `refreshAccount`).
  session.refresh_account(api).await?;
  api
    .write(Method::POST, PROBE, Some(&json!({ "baseUrl": OLLAMA, "credentialId": id })))
    .await?;
  // Disconnect first asks what the connection takes with it (`disconnect`).
  api
    .get::<Value>(&format!("/api/v1/me/models/disconnect-preview?credentialId={id}"))
    .await?;
  api.write::<Value>(Method::DELETE, &path, None).await?;
  // Disconnecting reads the account again too (`disconnect`, `refreshAccount`).
  session.refresh_account(api).await.map(drop)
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
/// then removes both. Each save sends only what changed (`saveRole`), naming the space the app is in.
async fn thinking_pill(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let (model, connection, main) = thinking_model(api, &session).await?;
  let provider = main.primary.as_ref().map(|primary| primary.provider.clone()).unwrap_or_default();
  let fallback = json!({ "provider": provider, "modelId": model.id, "credentialId": connection });
  let high = json!({ "provider": provider, "modelId": model.id, "credentialId": connection, "thinkingLevel": "high" });
  let main_path = format!("{MAIN}?spaceId={}", session.space);
  let approval_path = format!("/api/v1/me/models/approval?spaceId={}", session.space);
  for backups in [json!([fallback]), json!([high])] {
    api.write(Method::PUT, &main_path, Some(&json!({ "backups": backups }))).await?;
  }
  api
    .write(
      Method::PUT,
      &approval_path,
      Some(&json!({ "primary": picked(&main)?, "backups": [] })),
    )
    .await?;
  api.write(Method::PUT, &main_path, Some(&json!({ "backups": [] }))).await?;
  api
    .write(Method::PUT, &approval_path, Some(&json!({ "primary": null, "backups": [] })))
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

/// Creates a routine of the routine model test's bot on [`THINKING_MODEL`] at High, picked under Advanced, opens it again and deletes it.
/// Create sends the routine's model only because one was picked.
async fn routine_pick(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  session.open_chat(api, "Routine model").await?;
  let bot = session.bot("Routine model")?.id.clone();
  open_routines(api, &bot).await?;
  let provider = session
    .account
    .roles
    .main
    .primary
    .as_ref()
    .map(|primary| primary.provider.clone())
    .ok_or_else(|| no_such("main model", "seeded"))?;
  let request = CreateRoutine {
    name: "Model digest".to_owned(),
    instruction: "List what changed today.".to_owned(),
    crons: vec!["0 9 * * *".to_owned()],
    timezone: ROUTINE_TIME_ZONE.to_owned(),
    active: true,
    thread_id: None,
    model_provider: Some(provider),
    model_id: Some(THINKING_MODEL.to_owned()),
    thinking_level: Some(ThinkingLevel::High),
  };
  let path = format!("/api/v1/bots/{bot}/routines");
  let created: Routine = decode(&path, &api.write(Method::POST, &path, Some(&request)).await?)?;
  routine_history(api, &created.id).await?;
  routine_history(api, &created.id).await?;
  delete_routine(api, &created.id).await
}

/// The seeded space with its own models and none chosen (.mise/lib/seed-test-api.sql), where the onboarding step shows.
const UNMODELLED: &str = "/api/v1/spaces/019b0a00-0000-7000-8000-000000000302";

/// What the Models store reads again while it edits the space's own models (`refreshAccount` under `useSpaceModels`).
async fn refresh_space(api: &mut Api, session: &Session) -> Result<()> {
  session.refresh_account(api).await?;
  api.get::<Value>(&format!("{UNMODELLED}/models")).await?;
  api.get::<Value>(&format!("{UNMODELLED}/model-setup")).await.map(drop)
}

/// The OpenAI-compatible server the onboarding journey connects: nobody answers there, so no outside provider is contacted.
const UNREACHABLE: &str = "http://127.0.0.1:9/v1";

/// /onboarding in the default space leads on (a main model runs there); in the seeded space it shows the step, where an
/// OpenAI-compatible server with a typed model is connected and becomes that space's main model; its probe finds nobody. Then the connection is disconnected.
async fn onboarding(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  api.get::<Value>(&format!("/api/v1/spaces/{}/model-setup", session.space)).await?;
  api.get::<Value>(&format!("{UNMODELLED}/model-setup")).await?;
  api.get::<Value>(&format!("{UNMODELLED}/model-setup")).await?;
  // Whether the space has its own models (`spaceHasOwnModels`).
  api.get::<Value>(&format!("{UNMODELLED}/models")).await?;
  refresh_space(api, &session).await?;
  api
    .refused_write(Method::POST, PROBE, Some(&json!({ "baseUrl": UNREACHABLE })), 502)
    .await?;
  let id = Uuid::now_v7().to_string();
  let model = "local-model";
  // Our server stores no new connection without a key, so the journey types one; nobody answers at the server it names.
  let connection = json!({
    "provider": "openai-compatible",
    "label": "OpenAI-compatible",
    "baseUrl": UNREACHABLE,
    "apiKey": "fake-local-key",
    "settings": {
      "id": id,
      "provider": "openai-compatible",
      "label": "OpenAI-compatible",
      "hasKey": true,
      "authKind": "openai_compatible",
      "modelId": model,
      "baseUrl": UNREACHABLE,
      "apiProtocol": "chat-completions",
      "enabledModelIds": [model],
    },
  });
  let credential = format!("/api/v1/me/credentials/{id}");
  api.write(Method::PUT, &credential, Some(&connection)).await?;
  let primary = json!({ "primary": { "provider": "openai-compatible", "modelId": model, "credentialId": id } });
  api.write(Method::PUT, &format!("{UNMODELLED}/models/main"), Some(&primary)).await?;
  refresh_space(api, &session).await?;
  super::general_lists(api).await?;
  // Opening the saved connection looks for its server's models again with its saved key (`discoverModels`).
  api
    .refused_write(
      Method::POST,
      PROBE,
      Some(&json!({ "baseUrl": UNREACHABLE, "credentialId": id })),
      502,
    )
    .await?;
  api
    .get::<Value>(&format!("/api/v1/me/models/disconnect-preview?credentialId={id}"))
    .await?;
  api.write::<Value>(Method::DELETE, &credential, None).await?;
  session.refresh_account(api).await.map(drop)
}
