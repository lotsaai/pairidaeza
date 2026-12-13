//! The scenarios: each sends the requests one browser UI test's app sends, in the app's order, and checks what the API answers. A
//! scenario's name is its recording's (`app/testing/recordings/<name>.recording.json`), which that test imports.

mod account;
mod admin;
mod api;
mod app;
mod approvals;
mod async_ui;
mod bots;
mod computers;
mod create;
mod general;
mod labs;
mod memory;
mod mobile;
mod models;
mod organization;
mod search;
mod shell;
mod sidebar;
mod spaces;
mod transcript;
mod usage;
mod vault;
mod voice;

use std::pin::Pin;

use serde_json::{Value, json};

use crate::{Result, journeys::Session, recorder::Api};

/// A scenario's run over the API.
type Run = for<'a> fn(&'a mut Api) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>>;

/// One journey of the app, as the API sees it.
#[derive(Debug)]
pub(crate) struct Scenario {
  /// The name its recording is saved under.
  pub(crate) name: &'static str,
  /// It needs the test seed's data, so it runs against the test stack only.
  pub(crate) seeded: bool,
  pub(crate) run: Run,
}

/// Every scenario, in the order they run: later ones see what earlier ones saved, as the tests of a run do.
pub(crate) fn all() -> impl Iterator<Item = &'static Scenario> {
  [
    app::SCENARIOS,
    create::SCENARIOS,
    mobile::SCENARIOS,
    shell::SCENARIOS,
    account::SCENARIOS,
    general::SCENARIOS,
    approvals::SCENARIOS,
    vault::SCENARIOS,
    memory::SCENARIOS,
    voice::SCENARIOS,
    computers::SCENARIOS,
    usage::SCENARIOS,
    labs::SCENARIOS,
    bots::SCENARIOS,
    sidebar::SCENARIOS,
    transcript::SCENARIOS,
    models::SCENARIOS,
    organization::SCENARIOS,
    spaces::SCENARIOS,
    admin::SCENARIOS,
    search::SCENARIOS,
    api::SCENARIOS,
    async_ui::SCENARIOS,
  ]
  .into_iter()
  .flatten()
}

/// The app opens and the test acts on what it shows.
async fn open_only(api: &mut Api) -> Result<()> {
  Session::open(api).await.map(drop)
}

/// The app opens and the test opens the chat `title`.
async fn open_chat(api: &mut Api, title: &str) -> Result<()> {
  Session::open(api).await?.open_chat(api, title).await.map(drop)
}

/// What Settings > General reads as it opens: the lists its groups show.
async fn general_lists(api: &mut Api) -> Result<()> {
  api.get::<Value>("/api/v1/me/trusted-sites").await?;
  api.get::<Value>("/api/v1/me/api-keys").await?;
  api.get::<Value>("/api/v1/me/mcp-clients").await.map(drop)
}

/// The app opens, then Settings at General, where every settings test starts.
async fn settings_session(api: &mut Api) -> Result<Session> {
  let session = Session::open(api).await?;
  general_lists(api).await?;
  Ok(session)
}

/// Settings opened on a phone at General, then Organization: General's lists, then the organization's members.
async fn phone_settings(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  general_lists(api).await?;
  api.get::<Value>(&format!("/api/v1/orgs/{}/members", session.org)).await.map(drop)
}

/// Installs Notion, then uninstalls it when `remove` (app/src/features/integrations/catalog.ts).
async fn notion(session: &mut Session, api: &mut Api, remove: bool) -> Result<()> {
  let mut steps = vec![true];
  if remove {
    steps.push(false);
  }
  for install in steps {
    let mut connected = session.list("integrations", "connectedIds")?;
    let mut accounts = session.field("integrations", "accounts")?;
    if install {
      connected.push(json!("notion"));
      accounts["notion"] = json!(["Notion"]);
    } else {
      connected.retain(|id| id != &Value::from("notion"));
      accounts["notion"] = json!([]);
    }
    session
      .save_document(api, "integrations", json!({ "connectedIds": connected, "accounts": accounts }))
      .await?;
  }
  Ok(())
}
