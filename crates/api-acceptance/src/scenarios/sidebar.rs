//! The journeys of `app/src/features/conversations/sidebar.test.tsx`.

use std::time::Duration;

use protocol::RunState;
use reqwest::Method;
use serde_json::json;

use super::{Scenario, open_chat, open_only};
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "sidebar-create-menu",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-new-space-dialog",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-escape-search",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-activity-filters",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-activity-folds",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-activity-stop",
    seeded: true,
    run: |api| Box::pin(stop(api)),
  },
  Scenario {
    name: "sidebar-alt-up",
    seeded: true,
    run: |api| Box::pin(alt_up(api)),
  },
  Scenario {
    name: "sidebar-drag-reorder",
    seeded: true,
    run: |api| Box::pin(drag_reorder(api)),
  },
  Scenario {
    name: "sidebar-pin",
    seeded: true,
    run: |api| Box::pin(pin(api)),
  },
  Scenario {
    name: "sidebar-section",
    seeded: true,
    run: |api| Box::pin(section(api)),
  },
  Scenario {
    name: "sidebar-group",
    seeded: true,
    run: |api| Box::pin(group(api)),
  },
  Scenario {
    name: "sidebar-rail-toggle",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-rail-drag",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "sidebar-panel-resize",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "sidebar-panel-widest",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "sidebar-panel-over-chat",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "sidebar-spaces",
    seeded: true,
    run: |api| Box::pin(spaces(api)),
  },
];

/// Opens "Keys lower", then Alt+Up moves it one bot row up within its group until it is the group's first (`moveRow`).
async fn alt_up(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Keys lower").await?;
  let id = session.chat("Keys lower")?.id.clone();
  loop {
    let rows = session.group_bot_rows(&id)?;
    let Some(target) = rows
      .iter()
      .position(|row| *row == id)
      .and_then(|at| at.checked_sub(1))
      .and_then(|above| rows.get(above))
    else {
      return Ok(());
    };
    let target = target.clone();
    session.reorder(api, &id, &target).await?;
  }
}

/// Drags "Drag lower" onto "Drag upper" (`reorderChat`).
async fn drag_reorder(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let lower = session.chat("Drag lower")?.id.clone();
  let upper = session.chat("Drag upper")?.id.clone();
  session.reorder(api, &lower, &upper).await
}

/// Pins "Pin keeper"; a fresh session lists it under Pinned.
async fn pin(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.set_chat(api, "Pin keeper", json!({ "pinned": true })).await?;
  Session::open(api).await.map(drop)
}

/// Moves "Sectioned" into a new section; a fresh session lists it there.
async fn section(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_section_with(api, "Field notes", "Sectioned").await?;
  Session::open(api).await.map(drop)
}

/// A new group chat is listed in a fresh session.
async fn group(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_group(api, "Night shift", &["Writer", "Researcher"]).await?;
  Session::open(api).await.map(drop)
}

/// A second space, then its deletion.
async fn spaces(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let space = session.create_space(api, "Support").await?;
  session.delete_space(api, &space).await
}

/// The seeded bot whose running run `stop` stops (.mise/lib/seed-test-runs.sql).
const STOPPER: &str = "Stopper";

/// Opens "Stopper", whose run works, and presses Stop (`stopChat`): the space's change stream says its runs changed, and the app reads
/// them again, the run now cancelled.
async fn stop(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  session.open_chat(api, STOPPER).await?;
  let chat = session.chat(STOPPER)?.id.clone();
  let mut changes = api.follow(&format!("/api/v1/spaces/{}/activity/events", session.space)).await?;
  api.write::<()>(Method::POST, &format!("/api/v1/chats/{chat}/stop"), None).await?;
  api.until_change(&mut changes, "the stopped run", Duration::from_secs(10)).await?;
  let runs = session.runs(api).await?;
  if runs.iter().any(|run| run.thread_id == chat && run.status == RunState::Cancelled) {
    Ok(())
  } else {
    Err(no_such("cancelled run", STOPPER))
  }
}
