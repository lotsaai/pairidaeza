use std::path::{Path, PathBuf};

use bot_runtime_testsupport::Recorded as Flow;

pub(crate) struct Recorded;

impl Recorded {
  pub(crate) async fn start(scenario: &'static str) -> Flow {
    Flow::start(&Self::fixtures(), scenario).await
  }

  pub(crate) fn requests(scenario: &str) -> Vec<String> {
    Flow::requests(&Self::fixtures(), scenario)
  }

  fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
  }
}
