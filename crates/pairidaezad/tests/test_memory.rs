//! Writes the shared memory a fresh UI test workspace starts with (`.mise/lib/test-api.sh` `seed_test_api`), sealed as a bot's memory
//! tool writes it, into the run's database: what Settings > Memory shows for the test user's default space.

use std::path::Path;

use pairidaezad::{Config, import_memory};

#[tokio::test]
#[ignore = "seeds the UI test run's database"]
async fn import_test_memory() {
  rustls::crypto::aws_lc_rs::default_provider()
    .install_default()
    .expect("install rustls crypto provider");
  let config = Config::load().expect("load the API configuration");
  let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.mise/lib/seed-test-memory.json");
  import_memory(&config, &path).await.expect("import the test memory");
}
