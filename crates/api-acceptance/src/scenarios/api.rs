//! The journeys of `app/src/lib/api.test.tsx` and `app/src/lib/api-ui.test.tsx`: the client's saves through their test entry
//! (app/testing/api-test-app.tsx: the `language` preference, a trusted site, the default space's `MEMORY.md`), and saves that outlive a
//! session. Every journey puts back what it changed, as the entry's Reset does.

use reqwest::Method;
use serde_json::{Value, json};

use super::{Scenario, notion};
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "api-bootstrap",
    seeded: true,
    run: |api| Box::pin(bootstrap(api)),
  },
  Scenario {
    name: "api-sign-out",
    seeded: true,
    run: |api| Box::pin(sign_out(api)),
  },
  Scenario {
    name: "api-optimistic",
    seeded: true,
    run: |api| Box::pin(values(api, &["fr"])),
  },
  Scenario {
    name: "api-rapid",
    seeded: true,
    run: |api| Box::pin(values(api, &["de", "es", "es"])),
  },
  Scenario {
    name: "api-pessimistic",
    seeded: true,
    run: |api| Box::pin(pessimistic(api)),
  },
  Scenario {
    name: "api-snapshot",
    seeded: true,
    run: |api| Box::pin(snapshot(api)),
  },
  Scenario {
    name: "api-ui-fresh-session",
    seeded: true,
    run: |api| Box::pin(fresh_session(api)),
  },
  Scenario {
    name: "api-ui-conflict",
    seeded: true,
    run: |api| Box::pin(conflict(api)),
  },
];

/// The site Add item trusts.
const ADDED: &str = "added.example";

/// What the test entry reads when it opens: the workspace load, the trusted sites, and the default space's `MEMORY.md`.
struct Probe {
  space: String,
  note: Value,
}

impl Probe {
  async fn open(api: &mut Api) -> Result<Self> {
    let bootstrap: Value = api.get("/api/v1/data/bootstrap").await?;
    api.get::<Value>("/api/v1/me/trusted-sites").await?;
    let state = &bootstrap["documents"]["workspace"]["state"];
    let organization = &state["organizations"][0]["id"];
    let space = state["spaces"]
      .as_array()
      .into_iter()
      .flatten()
      .find(|space| &space["organizationId"] == organization)
      .and_then(|space| space["id"].as_str())
      .ok_or_else(|| no_such("space", "default"))?
      .to_owned();
    let docs: Vec<Value> = api.get(&format!("/api/v1/spaces/{space}/memory")).await?;
    let note = docs
      .into_iter()
      .find(|doc| doc["path"] == "MEMORY.md")
      .ok_or_else(|| no_such("memory document", "MEMORY.md"))?;
    Ok(Self { space, note })
  }

  fn note_path(&self) -> Result<String> {
    let id = self.note["id"].as_str().ok_or_else(|| no_such("memory document id", "MEMORY.md"))?;
    Ok(format!("/api/v1/spaces/{}/memory/{id}", self.space))
  }

  /// The note's save from the revision this entry read.
  fn noted(&self) -> Value {
    json!({ "content": format!("{}\nNoted.", self.note["content"].as_str().unwrap_or_default()), "expectedRevision": self.note["revision"] })
  }
}

async fn language(api: &mut Api, language: &str) -> Result<()> {
  api
    .write(Method::PATCH, "/api/v1/me/preferences", Some(&json!({ "language": language })))
    .await
    .map(drop)
}

/// Reset: the language back to `en`, the added site gone, the note's text back.
async fn reset(api: &mut Api, probe: &Probe, added: bool) -> Result<()> {
  language(api, "en").await?;
  if added {
    api
      .write::<Value>(Method::DELETE, &format!("/api/v1/me/trusted-sites/{ADDED}"), None)
      .await?;
  }
  let docs: Vec<Value> = api.get(&format!("/api/v1/spaces/{}/memory", probe.space)).await?;
  let index = docs
    .iter()
    .find(|doc| doc["id"] == probe.note["id"])
    .ok_or_else(|| no_such("memory document", "MEMORY.md"))?;
  if index["content"] != probe.note["content"] {
    let body = json!({ "content": probe.note["content"], "expectedRevision": index["revision"] });
    api.write(Method::PUT, &probe.note_path()?, Some(&body)).await?;
  }
  Ok(())
}

async fn bootstrap(api: &mut Api) -> Result<()> {
  Probe::open(api).await.map(drop)
}

/// "Third" is saved, then the session signs out on the browser server before the save's answer arrives.
async fn sign_out(api: &mut Api) -> Result<()> {
  Probe::open(api).await?;
  language(api, "es").await?;
  api.sign_out().await
}

/// Saves each language in turn, then a new session reads the last back and puts it back.
async fn values(api: &mut Api, languages: &[&str]) -> Result<()> {
  Probe::open(api).await?;
  for each in languages {
    language(api, each).await?;
  }
  let fresh = Probe::open(api).await?;
  reset(api, &fresh, false).await
}

async fn pessimistic(api: &mut Api) -> Result<()> {
  let probe = Probe::open(api).await?;
  api
    .write(Method::POST, "/api/v1/me/trusted-sites", Some(&json!({ "site": ADDED })))
    .await?;
  reset(api, &probe, true).await
}

/// Refresh reads the preferences again before the save of "second" goes out.
async fn snapshot(api: &mut Api) -> Result<()> {
  let probe = Probe::open(api).await?;
  api.get::<Value>("/api/v1/me/preferences").await?;
  language(api, "fr").await?;
  reset(api, &probe, false).await
}

/// A created bot and an installed app are there in a fresh session.
async fn fresh_session(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_bot(api, "Persistence probe").await?;
  notion(&mut session, api, false).await?;
  Session::open(api).await.map(drop)
}

/// Two entries read the note; one saves it, and the other's save from the old revision is refused. The first puts it back.
async fn conflict(api: &mut Api) -> Result<()> {
  let stale = Probe::open(api).await?;
  let other = Probe::open(api).await?;
  api.write(Method::PUT, &other.note_path()?, Some(&other.noted())).await?;
  api
    .refused_write(Method::PUT, &stale.note_path()?, Some(&stale.noted()), 409)
    .await?;
  reset(api, &other, false).await
}
