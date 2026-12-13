//! The journey of `app/src/features/usage/usage.test.tsx`: Settings > Usage reads the test user's breakdown for the last thirty days,
//! then for the last seven when the date range changes.

use protocol::UsageBreakdown;

use super::{Scenario, settings_session};
use crate::{Result, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "usage-settings",
  seeded: false,
  run: |api| Box::pin(settings(api)),
}];

async fn settings(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  api.get::<UsageBreakdown>("/api/v1/me/usage?range=30d").await?;
  api.get::<UsageBreakdown>("/api/v1/me/usage?range=7d").await?;
  Ok(())
}
