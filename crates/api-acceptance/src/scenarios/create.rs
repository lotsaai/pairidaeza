//! The journeys of `app/create.test.tsx`.

use super::{Scenario, open_only};
use crate::{Result, journeys::Session, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "create-group",
    seeded: true,
    run: |api| Box::pin(group(api)),
  },
  Scenario {
    name: "create-filter-none",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
];

/// A group of the writer and the researcher, named once both are in.
async fn group(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  session.create_group(api, "Launch crew", &["Writer", "Researcher"]).await
}
