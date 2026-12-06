//! A migrated PostgreSQL database per test, dropped at teardown.

use std::{env, process::Command};

use deadpool_postgres::Pool;
use pairidaezad_storage::postgres_pool;
use test_context::AsyncTestContext;
use url::Url;
use uuid::Uuid;

pub(crate) struct Database {
  admin: Pool,
  name: String,
  pub(crate) pool: Pool,
}

impl AsyncTestContext for Database {
  async fn setup() -> Self {
    let url = env::var("PAIRIDAEZA_DATABASE_URL").expect("database URL");
    let admin = postgres_pool(&url).expect("admin pool");
    let client = admin.get().await.expect("admin connection");
    let name = format!("bot_test_{}", Uuid::now_v7().simple());
    client
      .batch_execute(&format!("CREATE DATABASE \"{name}\""))
      .await
      .expect("create database");
    let mut database_url = Url::parse(&url).expect("database URL");
    database_url.set_path(&name);
    let status = Command::new("mise")
      .args(["run", "migration:run"])
      .env("DATABASE_URL", database_url.as_str())
      .status();
    if !matches!(status, Ok(exit) if exit.success()) {
      client
        .batch_execute(&format!("DROP DATABASE \"{name}\""))
        .await
        .expect("drop test database after migration failure");
      panic!("migration:run failed: {status:?}");
    }
    drop(client);
    let pool = postgres_pool(database_url.as_str()).expect("test database pool");
    Self { admin, name, pool }
  }

  async fn teardown(self) {
    self.pool.close();
    drop(self.pool);
    self
      .admin
      .get()
      .await
      .expect("admin connection")
      .batch_execute(&format!("DROP DATABASE \"{}\" WITH (FORCE)", self.name))
      .await
      .expect("drop database");
  }
}
