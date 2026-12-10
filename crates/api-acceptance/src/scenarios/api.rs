//! The journeys of `app/src/lib/api.test.tsx` and `app/src/lib/api-ui.test.tsx`: the document stores' saves through their test entry
//! (app/testing/api-test-app.tsx, the `voice` document), and saves that outlive a session.

use serde_json::{Value, json};

use super::{Scenario, notion};
use crate::{Result, journeys::Session, recorder::Api};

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
    run: |api| Box::pin(values(api, &["second"], true)),
  },
  Scenario {
    name: "api-rapid",
    seeded: true,
    run: |api| Box::pin(values(api, &["first", "third", "third"], true)),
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

async fn bootstrap(api: &mut Api) -> Result<()> {
  Session::bootstrap(api).await.map(drop)
}

/// "Third" is saved, then the session signs out on the browser server before the save's answer arrives.
async fn sign_out(api: &mut Api) -> Result<()> {
  values(api, &["third"], false).await?;
  api.sign_out().await
}

/// Saves each of `values` as the voice server URL, then, when `fresh`, a new session reads them back.
async fn values(api: &mut Api, values: &[&str], fresh: bool) -> Result<()> {
  let mut session = Session::bootstrap(api).await?;
  for value in values {
    session.save_document(api, "voice", json!({ "serverUrl": value })).await?;
  }
  if fresh {
    Session::bootstrap(api).await?;
  }
  Ok(())
}

/// The voice connections with "added", as Add item saves them.
fn with_added(session: &Session) -> Result<Value> {
  let mut connected = session.list("voice", "connected")?;
  if !connected.contains(&json!("added")) {
    connected.push(json!("added"));
  }
  Ok(json!({ "connected": connected }))
}

async fn pessimistic(api: &mut Api) -> Result<()> {
  let mut session = Session::bootstrap(api).await?;
  let changes = with_added(&session)?;
  session.save_document(api, "voice", changes).await
}

/// Refresh reads the document again before the save of "second" goes out.
async fn snapshot(api: &mut Api) -> Result<()> {
  let mut session = Session::bootstrap(api).await?;
  api.get::<Value>("/api/v1/data/bootstrap").await?;
  session.save_document(api, "voice", json!({ "serverUrl": "second" })).await
}

/// A created bot and an installed app are there in a fresh session.
async fn fresh_session(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_bot(api, "Persistence probe").await?;
  notion(&mut session, api, false).await?;
  Session::open(api).await.map(drop)
}

/// Two sessions load the document; one saves, and the other's save under the old revision is refused.
async fn conflict(api: &mut Api) -> Result<()> {
  let mut stale = Session::bootstrap(api).await?;
  let mut other = Session::bootstrap(api).await?;
  other.save_document(api, "voice", json!({ "serverUrl": "first" })).await?;
  let changes = with_added(&stale)?;
  stale.save_stale_document(api, "voice", changes).await
}
