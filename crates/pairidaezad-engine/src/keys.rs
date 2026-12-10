//! Key management: proving the master key is available, and rotating and rewrapping the data keys of every keyring.

use deadpool_postgres::Pool;
use pairidaeza_cipher::ContentCipher;
use pairidaezad_storage::ListKeyringsAfter;

use crate::Result;

/// How many keyrings one maintenance page reads.
const PAGE: i64 = 500;

/// The keyrings of every space and every user: whether the configured master key opens them, and their data key versions.
#[derive(Clone, Debug)]
pub struct KeyManagement {
  pool: Pool,
  cipher: ContentCipher,
}

impl KeyManagement {
  /// Key management for the keyrings stored behind `pool` and opened by `cipher`, without accessing either.
  pub fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// Prove that the key provider wraps and unwraps, and that every stored keyring is wrapped by the configured master key and its
  /// active data key unwraps, so that the server refuses to start rather than fail on the first message it cannot open.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error naming the keyring whose master key is not the configured one, or the key
  /// provider's error when a keyring's active data key does not unwrap.
  pub async fn check(&self) -> Result<()> {
    self.cipher.check_wrapping().await?;
    self
      .each_keyring(async |keyring| Ok(self.cipher.check_keyring(keyring).await?))
      .await
  }

  /// Give every keyring that has no beacon version one, so its space's messages can be indexed for search: keyrings created before
  /// search have none. Answers how many keyrings gained one; running it again changes nothing.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a new beacon key cannot be wrapped or a keyring cannot be written.
  pub async fn add_beacon_versions(&self) -> Result<u64> {
    let mut added = 0_u64;
    self
      .each_keyring(async |keyring| {
        if self.cipher.add_beacon_version(keyring).await? {
          added = added.saturating_add(1);
        }
        Ok(())
      })
      .await?;
    Ok(added)
  }

  /// Wrap again, under the master key version that wraps new data keys, every data key that an older version wraps, so the old
  /// master key version can be retired. Answers how many data keys moved.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a data key does not unwrap or wrap.
  pub async fn rewrap(&self) -> Result<u64> {
    let mut rewrapped = 0_u64;
    self
      .each_keyring(async |keyring| {
        rewrapped = rewrapped.saturating_add(self.cipher.rewrap(keyring).await?);
        Ok(())
      })
      .await?;
    Ok(rewrapped)
  }

  /// Give every keyring a new data key version that seals from now on; older versions keep opening until `Transcripts::reseal` and
  /// `Credentials::reseal` move the values. Answers how many keyrings rotated.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a new data key cannot be wrapped or a keyring cannot be written.
  pub async fn rotate(&self) -> Result<u64> {
    let mut rotated = 0_u64;
    self
      .each_keyring(async |keyring| {
        self.cipher.rotate(keyring).await?;
        rotated = rotated.saturating_add(1);
        Ok(())
      })
      .await?;
    Ok(rotated)
  }

  /// Stop the keyrings' background work and wait for it to end.
  pub async fn shutdown(&self) {
    self.cipher.shutdown().await;
  }

  /// Visit the identifier of every keyring, one page after another.
  async fn each_keyring(&self, mut visit: impl AsyncFnMut(&str) -> Result<()>) -> Result<()> {
    let client = self.pool.get().await?;
    let mut after: Option<String> = None;
    loop {
      let rows = ListKeyringsAfter::builder()
        .after(after.as_deref())
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(());
      };
      after = Some(last.id.clone());
      for row in &rows {
        visit(&row.id).await?;
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    Error, Identity,
    test_database::{Database, bot, say, sign_in_with_model as sign_in, test_cipher},
  };
  use deadpool_postgres::Client;
  use pairidaeza_cipher::{Error as CipherError, KeyringError, sealed_key_id};
  use pairidaeza_secrets::{Keys, MasterKeyVersion, SymmetricKeyFormat, memory_secrets};
  use pairidaezad_storage::keyring_store;
  use protocol::{MessageBlock, MessagesQuery, TextBlock};
  use secret_vault_value::SecretValue;
  use std::num::NonZeroU32;
  use test_context::test_context;

  /// A cipher over the keyrings of `database_url`, under the KEK id `kek_id` with the master key `versions`: version 1 holds the 32
  /// zero bytes of the test cipher's master key, and version 2 holds 32 bytes of 7.
  async fn cipher(database_url: &str, kek_id: &str, versions: &[u32]) -> ContentCipher {
    let secrets = memory_secrets([
      ("v1".to_owned(), SecretValue::from(format!("{}=", "A".repeat(43)))),
      ("v2".to_owned(), SecretValue::from(format!("{}Bwc=", "BwcH".repeat(10)))),
    ]);
    let versions: Vec<MasterKeyVersion> = versions
      .iter()
      .map(|version| MasterKeyVersion {
        version: NonZeroU32::new(*version).expect("non-zero"),
        secret: format!("v{version}"),
      })
      .collect();
    let keys = Keys::local(secrets.as_ref(), kek_id, &versions, SymmetricKeyFormat::Base64)
      .await
      .expect("keys");
    ContentCipher::new(keyring_store(database_url).expect("keyring store"), keys).expect("cipher")
  }

  fn keys(database: &Database, cipher: &ContentCipher) -> KeyManagement {
    KeyManagement::new(database.pool.clone(), cipher.clone())
  }

  async fn texts(database: &Database, cipher: &ContentCipher, person: &Identity, thread: &str) -> Vec<MessageBlock> {
    database
      .engine_with(cipher.clone())
      .page(person, thread, MessagesQuery::default())
      .await
      .expect("page")
      .messages
      .into_iter()
      .flat_map(|message| message.blocks)
      .collect()
  }

  fn text(words: &str) -> MessageBlock {
    MessageBlock::Text(TextBlock { text: words.into() })
  }

  async fn sealing_key_ids(client: &Client) -> Vec<u32> {
    client
      .query("SELECT blocks FROM messages ORDER BY id", &[])
      .await
      .expect("messages")
      .iter()
      .map(|row| {
        let blocks: Vec<u8> = row.get(0);
        sealed_key_id(&blocks).expect("sealed")
      })
      .collect()
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn rewrapping_moves_every_key_to_the_new_master_key_version_so_the_old_one_can_go(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    say(database, &ada, &thread, "kept").await;

    let only_new = cipher(&database.url, "pairidaeza", &[2]).await;
    assert!(matches!(
      keys(database, &only_new).check().await,
      Err(Error::Cipher(CipherError::Keyring(KeyringError::KmsAead(_))))
    ));
    let elsewhere = cipher(&database.url, "elsewhere", &[1]).await;
    assert!(matches!(
      keys(database, &elsewhere).check().await,
      Err(Error::Cipher(CipherError::Keyring(KeyringError::KekMismatch(mismatch))))
        if mismatch.keyring.as_str() == format!("space.{}", ada.space_id)
    ));
    let rotating = cipher(&database.url, "pairidaeza", &[1, 2]).await;
    let rotating_keys = keys(database, &rotating);
    rotating_keys.check().await.expect("both master key versions resolve");
    assert_eq!(
      rotating_keys.rewrap().await.expect("rewrap"),
      4,
      "the sealing and beacon keys of the space's keyring and of the person's, which seals their model credential"
    );
    assert_eq!(rotating_keys.rewrap().await.expect("rewrap again"), 0, "nothing left to rewrap");

    let only_new = cipher(&database.url, "pairidaeza", &[2]).await;
    keys(database, &only_new)
      .check()
      .await
      .expect("the old master key version is no longer needed");
    assert_eq!(texts(database, &only_new, &ada.identity, &thread).await, [text("kept")]);
    for cipher in [only_new, elsewhere, rotating] {
      cipher.shutdown().await;
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn resealing_moves_every_message_to_its_spaces_active_key_version(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    say(database, &ada, &thread, "old").await;
    assert_eq!(
      database.engine.keys.rotate().await.expect("rotate"),
      2,
      "the space's keyring and the person's"
    );
    say(database, &ada, &thread, "new").await;
    let client = database.pool.get().await.expect("connection");
    assert_eq!(
      sealing_key_ids(&client).await,
      [1, 2],
      "the rotation seals new messages under its version"
    );

    let transcripts = &database.engine.transcripts;
    assert_eq!(transcripts.reseal().await.expect("reseal"), 1);
    assert_eq!(transcripts.reseal().await.expect("reseal again"), 0);
    assert_eq!(sealing_key_ids(&client).await, [2, 2]);
    let restarted = test_cipher(&database.url).await;
    assert_eq!(
      texts(database, &restarted, &ada.identity, &thread).await,
      [text("new"), text("old")]
    );
    restarted.shutdown().await;
  }
}
