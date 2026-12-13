//! The journey of `app/src/features/preferences/labs.test.tsx`: Settings > Labs turns Mail on and back off, so the test user keeps
//! no Labs feature.

use protocol::{LabFeature, LabToggle, PreferencesPatch};
use reqwest::Method;

use super::{Scenario, settings_session};
use crate::{Result, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "labs-settings",
  seeded: true,
  run: |api| Box::pin(settings(api)),
}];

async fn settings(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  for enabled in [true, false] {
    let patch = PreferencesPatch {
      lab_toggle: Some(LabToggle {
        feature: LabFeature::Mail,
        enabled,
      }),
      ..PreferencesPatch::default()
    };
    api.write(Method::PATCH, "/api/v1/me/preferences", Some(&patch)).await?;
  }
  Ok(())
}
