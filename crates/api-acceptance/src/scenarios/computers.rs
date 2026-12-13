//! The journey of `app/src/features/computer/computer.test.tsx`: Settings > Computers against the computer routes. The test stack shows
//! computer settings and runs no sandbox provider, so the page says computers are off; opening it reads the paired devices again, and
//! Check again reads the setup once more and finds computers still off. The test user pairs no device, so the page says how to add one.

use protocol::{ComputerSetup, UserDeviceList};

use super::{Scenario, settings_session};
use crate::{Result, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "computer-settings",
  seeded: false,
  run: |api| Box::pin(settings(api)),
}];

async fn settings(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  api.get::<UserDeviceList>("/api/v1/me/devices").await?;
  api.get::<ComputerSetup>("/api/v1/me/computers").await?;
  Ok(())
}
