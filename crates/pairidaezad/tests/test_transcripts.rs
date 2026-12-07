//! Stores the transcripts a fresh UI test workspace starts with (`.mise/lib/test-api.sh` `seed_test_api`), sealed like sent messages,
//! into the run's database: the bots' questions, replies and tool steps the UI tests answer and quote.

use std::path::Path;

use pairidaezad::{Config, import_transcript};

#[tokio::test]
#[ignore = "seeds the UI test run's database"]
async fn import_test_transcripts() {
  rustls::crypto::aws_lc_rs::default_provider()
    .install_default()
    .expect("install rustls crypto provider");
  let config = Config::load().expect("load the API configuration");
  let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.mise/lib/seed-test-transcripts.json");
  import_transcript(&config, &path).await.expect("import the test transcripts");
}
