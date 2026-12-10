//! The journeys of `app/shell.test.tsx`.

use super::{Scenario, open_chat};
use crate::{Result, journeys::Session, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "shell-panel-beside",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Writer")),
  },
  Scenario {
    name: "shell-panel-per-chat",
    seeded: true,
    run: |api| Box::pin(panel_per_chat(api)),
  },
  Scenario {
    name: "shell-details-replace-group",
    seeded: true,
    run: |api| Box::pin(open_chat(api, "Chief of Staff")),
  },
  Scenario {
    name: "shell-delete-open-chat",
    seeded: true,
    run: |api| Box::pin(delete_open_chat(api)),
  },
];

/// The writer's chat, the researcher's, then the writer's again.
async fn panel_per_chat(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  for title in ["Writer", "Researcher", "Writer"] {
    session.open_chat(api, title).await?;
  }
  Ok(())
}

/// Opens the seed's "Doomed panel" chat and deletes its bot.
async fn delete_open_chat(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.open_chat(api, "Doomed panel").await?;
  session.delete_bot(api, "Doomed panel").await
}
