//! The model flows of this crate's tests: recorded once from the provider the test configuration names into `fixtures/flows`, and
//! replayed by every test run. `mise run record:model-flows` records them again.

use std::path::{Path, PathBuf};

use bot_runtime_testsupport::Recorded as Flow;

/// This crate's recorded flows.
pub(crate) struct Recorded;

impl Recorded {
  /// The flow of `scenario`: its recording, or the configured provider itself when recording.
  pub(crate) async fn start(scenario: &'static str) -> Flow {
    Flow::start(&Self::fixtures(), scenario).await
  }

  /// The bodies of the requests the recorded flow of `scenario` made, in order. Read once the flow has finished.
  pub(crate) fn requests(scenario: &str) -> Vec<String> {
    Flow::requests(&Self::fixtures(), scenario)
  }

  /// Where the crate keeps what it recorded.
  fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
  }
}
