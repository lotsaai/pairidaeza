//! Credentials: a user's model API keys, sealed at rest under the user's own keyring and opened only for the user's runs.

use deadpool_postgres::Pool;
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, Keyring, Location, SecretValue};
use pairidaezad_storage::{
  DeleteModelCredential, GetModelCredential, GetUserId, ListSealedModelCredentials, ResealModelCredential, UpsertModelCredential,
};
use protocol::SaveModelCredential;

use crate::{Error, Identity, Result};

/// The sealed API key of a model credential, as the authenticated data names it.
static API_KEY: FieldSpec = FieldSpec::new(EntityKind::from_static("model_credential"), FieldName::from_static("api_key"));

/// How many credentials one page of resealing reads.
const PAGE: i64 = 500;

/// Where the key of the user `user_id`'s connection `id` is sealed: under the user's keyring, bound to the connection and the user.
fn api_key_location<'a>(user_id: &'a str, id: &'a str) -> Location<'a> {
  Location {
    keyring: Keyring::User(user_id),
    field: &API_KEY,
    row_id: id,
    owner: user_id,
  }
}

/// Each user's model API keys, one per model connection, sealed under the user's keyring.
#[derive(Clone, Debug)]
pub struct Credentials {
  pool: Pool,
  cipher: ContentCipher,
}

impl Credentials {
  /// The credentials stored behind `pool`, sealed with `cipher`, without accessing either.
  pub fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// Store the caller's API key for their connection `id`, replacing any stored before.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, a cipher error when the key does not seal, or a database error.
  pub async fn save(&self, caller: &Identity, id: &str, request: SaveModelCredential) -> Result<()> {
    let client = self.pool.get().await?;
    let user_id = GetUserId::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?
      .id;
    let api_key = SecretValue::from(request.api_key.into_bytes());
    let sealed = self.cipher.seal(&api_key_location(&user_id, id), &api_key).await?;
    UpsertModelCredential::builder()
      .id(id)
      .provider(&request.provider)
      .base_url(request.base_url.as_deref())
      .api_key(&sealed)
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(())
  }

  /// Delete the caller's API key for their connection `id`; deleting one that is not stored changes nothing.
  ///
  /// # Errors
  /// Returns a database error.
  pub async fn delete(&self, caller: &Identity, id: &str) -> Result<()> {
    let client = self.pool.get().await?;
    DeleteModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_many(&client)
      .await?;
    Ok(())
  }

  /// The caller's API key for their connection `id`.
  ///
  /// # Errors
  /// Returns not found when no key is stored, a cipher error when the stored key does not open, or a database error.
  pub async fn api_key(&self, caller: &Identity, id: &str) -> Result<SecretValue> {
    let client = self.pool.get().await?;
    let row = GetModelCredential::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(id)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    Ok(self.cipher.open(&api_key_location(&row.user_id, id), row.api_key).await?)
  }

  /// Seal again, under its user keyring's active data key version, every key sealed under another. Answers how many keys were
  /// sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a key does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after: Option<(String, String)> = None;
    loop {
      let rows = ListSealedModelCredentials::builder()
        .after_user_id(after.as_ref().map(|(user_id, _)| user_id.as_str()))
        .after_id(after.as_ref().map(|(_, id)| id.as_str()))
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some((last.user_id.clone(), last.id.clone()));
      for row in rows {
        let location = api_key_location(&row.user_id, &row.id);
        let Some(sealed) = self.cipher.reseal::<SecretValue>(&location, row.api_key.clone()).await? else {
          continue;
        };
        // A key saved since it was read was sealed by its writer under the active version already.
        let replaced = ResealModelCredential::builder()
          .api_key(&sealed)
          .user_id(&row.user_id)
          .id(&row.id)
          .previous(&row.api_key)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, sign_in};
  use pairidaeza_cipher::sealed_key_id;
  use test_context::test_context;

  fn request(api_key: &str) -> SaveModelCredential {
    SaveModelCredential {
      provider: "openai".into(),
      base_url: None,
      api_key: api_key.into(),
    }
  }

  async fn save(database: &Database, person: &Person, id: &str, api_key: &str) {
    database
      .engine
      .credentials
      .save(&person.identity, id, request(api_key))
      .await
      .expect("save");
  }

  async fn opened(database: &Database, person: &Person, id: &str) -> Result<String> {
    let key = database.engine.credentials.api_key(&person.identity, id).await?;
    Ok(key.as_sensitive_str().to_owned())
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_saved_key_opens_to_the_same_value_for_its_user(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, "openai-1", "sk-ada").await;

    assert_eq!(opened(database, &ada, "openai-1").await.expect("open"), "sk-ada");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn saving_the_same_connection_again_replaces_the_key(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, "openai-1", "sk-old").await;
    save(database, &ada, "openai-1", "sk-new").await;

    assert_eq!(opened(database, &ada, "openai-1").await.expect("open"), "sk-new");
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn another_user_cannot_open_a_key_under_the_same_connection_id(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bea = sign_in(database, "bea").await;
    save(database, &ada, "openai-1", "sk-ada").await;

    assert!(matches!(opened(database, &bea, "openai-1").await, Err(Error::NotFound)));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_sealed_key_copied_into_another_users_row_does_not_open(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bea = sign_in(database, "bea").await;
    save(database, &ada, "openai-1", "sk-ada").await;
    save(database, &bea, "openai-1", "sk-bea").await;
    let client = database.pool.get().await.expect("connection");
    client
      .execute(
        "UPDATE model_credentials SET api_key = (SELECT api_key FROM model_credentials WHERE user_id = $1) WHERE user_id = $2",
        &[&ada.user_id, &bea.user_id],
      )
      .await
      .expect("copy");

    assert!(matches!(opened(database, &bea, "openai-1").await, Err(Error::Cipher(_))));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_key_twice_succeeds_and_leaves_it_not_found(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, "openai-1", "sk-ada").await;
    let credentials = &database.engine.credentials;
    credentials.delete(&ada.identity, "openai-1").await.expect("delete");
    credentials.delete(&ada.identity, "openai-1").await.expect("delete again");

    assert!(matches!(opened(database, &ada, "openai-1").await, Err(Error::NotFound)));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn deleting_a_user_deletes_their_keyring(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, "openai-1", "sk-ada").await;
    let client = database.pool.get().await.expect("connection");
    // The user's bots name them as creator; their personal organization goes first, taking its bots with it.
    client
      .execute("DELETE FROM organizations WHERE personal_user_id = $1", &[&ada.user_id])
      .await
      .expect("delete organization");
    client
      .execute("DELETE FROM users WHERE id = $1", &[&ada.user_id])
      .await
      .expect("delete user");

    let keyrings = client
      .query_one(
        "SELECT count(*) FROM kms_keyrings WHERE id = $1",
        &[&format!("user.{}", ada.user_id)],
      )
      .await
      .expect("count");
    assert_eq!(keyrings.get::<_, i64>(0), 0);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn resealing_after_a_rotation_moves_keys_to_the_active_version(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    save(database, &ada, "openai-1", "sk-old").await;
    database.engine.keys.rotate().await.expect("rotate");
    save(database, &ada, "openai-2", "sk-new").await;

    database.engine.credentials.reseal().await.expect("reseal");

    let client = database.pool.get().await.expect("connection");
    let versions: Vec<u32> = client
      .query("SELECT api_key FROM model_credentials ORDER BY id", &[])
      .await
      .expect("sealed keys")
      .iter()
      .map(|row| sealed_key_id(&row.get::<_, Vec<u8>>(0)).expect("sealed"))
      .collect();
    assert_eq!(versions[0], versions[1], "the old key is sealed under the version new keys use");
  }
}
