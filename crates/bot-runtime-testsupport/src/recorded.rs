//! Model flows recorded once from the provider the test configuration names, and replayed through Rig's own client. Every test run
//! replays the recordings; `mise run record:model-flows` records the flows again from the provider.

use std::{
  env,
  fmt::{self, Debug, Formatter},
  path::Path,
};

use bot_runtime::{Credential, ModelConnection};
use rig_cassette::http::{CassetteSpec, ProviderCassette, recorded_interaction_bodies};
use secrecy::SecretString;

/// The directory of the recordings, under a crate's fixtures.
const FLOWS: &str = "flows";

/// One recorded flow: the provider's own replies to the requests a scenario makes.
pub struct Recorded {
  /// The recording being replayed, or made.
  cassette: ProviderCassette,
}

impl Debug for Recorded {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Recorded").finish_non_exhaustive()
  }
}

impl Recorded {
  /// The flow of `scenario` among the recordings under `fixtures`: its recording, or the configured provider itself when recording.
  ///
  /// # Panics
  /// Panics when the test configuration names no provider, or the flow has no recording to replay.
  pub async fn start(fixtures: &Path, scenario: &'static str) -> Self {
    let provider = Self::setting("PAIRIDAEZA_TEST_MODEL_BASE_URL");
    Self {
      cassette: ProviderCassette::start(fixtures, FLOWS, scenario, &provider).await,
    }
  }

  /// The flow of `scenario`, as [`Recorded::start`], replayed by the coarse shape of each request rather than its exact body: for a
  /// flow whose requests carry what differs on every run, such as the identifiers and times the schedule tools answer.
  ///
  /// # Panics
  /// Panics when the test configuration names no provider, or the flow has no recording to replay.
  pub async fn start_shaped(fixtures: &Path, scenario: &'static str) -> Self {
    let provider = Self::setting("PAIRIDAEZA_TEST_MODEL_BASE_URL");
    Self {
      cassette: ProviderCassette::start(fixtures, FLOWS, CassetteSpec::new(scenario).shape_matched(), &provider).await,
    }
  }

  /// The bodies of the requests the recorded flow of `scenario` under `fixtures` made, in order. Read once the flow has finished.
  #[must_use]
  pub fn requests(fixtures: &Path, scenario: &str) -> Vec<String> {
    recorded_interaction_bodies(fixtures, FLOWS, scenario)
      .into_iter()
      .map(|(request, _)| request)
      .collect()
  }

  /// The configured model, reached through the flow with the provider's key.
  ///
  /// # Panics
  /// Panics when the test configuration lacks the model's provider, name or key variable.
  #[must_use]
  pub fn connection(&self) -> ModelConnection {
    Self::keyed(
      self.cassette.base_url(),
      self.cassette.api_key(&Self::setting("PAIRIDAEZA_TEST_MODEL_KEY_VAR")),
    )
  }

  /// The configured model, reached through the flow with a key the provider rejects.
  ///
  /// # Panics
  /// Panics when the test configuration lacks the model's provider or name.
  #[must_use]
  pub fn wrong_key(&self) -> ModelConnection {
    Self::keyed(self.cassette.base_url(), self.cassette.bogus_api_key())
  }

  /// The configured model at an address nothing answers, for a test that queues runs and calls no model.
  ///
  /// # Panics
  /// Panics when the test configuration lacks the model's provider or name.
  #[must_use]
  pub fn uncalled() -> ModelConnection {
    Self::keyed("http://127.0.0.1:1".to_owned(), "uncalled".to_owned())
  }

  /// Ends the flow: a replay must have used every recorded reply, and a recording is kept.
  pub async fn finish(self) {
    self.cassette.finish().await;
  }

  /// The configured model at `base_url`, reached with `key`.
  fn keyed(base_url: String, key: String) -> ModelConnection {
    ModelConnection {
      provider: Self::setting("PAIRIDAEZA_TEST_MODEL_PROVIDER"),
      base_url: Some(base_url),
      model: Self::setting("PAIRIDAEZA_TEST_MODEL"),
      credential: Credential::ApiKey(SecretString::from(key)),
      connection: None,
      own_model: false,
      thinking: None,
      max_tokens: None,
    }
  }

  /// What the test configuration sets `name` to.
  fn setting(name: &str) -> String {
    env::var(name).unwrap_or_else(|error| panic!("{name}: {error}"))
  }
}
