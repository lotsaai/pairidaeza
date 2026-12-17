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

type Run = for<'a> fn(&'a mut Api) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>>;

#[derive(Debug)]
pub(crate) struct Scenario {
  pub(crate) name: &'static str,
  pub(crate) seeded: bool,
  pub(crate) run: Run,
}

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

async fn open_only(api: &mut Api) -> Result<()> {
  Session::open(api).await.map(drop)
}

async fn open_chat(api: &mut Api, title: &str) -> Result<()> {
  Session::open(api).await?.open_chat(api, title).await.map(drop)
}

async fn general_lists(api: &mut Api) -> Result<()> {
  api.get::<Value>("/api/v1/me/trusted-sites").await?;
  api.get::<Value>("/api/v1/me/api-keys").await?;
  api.get::<Value>("/api/v1/me/mcp-clients").await.map(drop)
}

async fn settings_session(api: &mut Api) -> Result<Session> {
  let session = Session::open(api).await?;
  general_lists(api).await?;
  Ok(session)
}

async fn phone_settings(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  general_lists(api).await?;
  api.get::<Value>(&format!("/api/v1/orgs/{}/members", session.org)).await.map(drop)
}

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
