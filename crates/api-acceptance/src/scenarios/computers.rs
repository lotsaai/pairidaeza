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
