//! Key maintenance: proving the master key is available, and rotating and rewrapping the spaces' data keys.

use deadpool_postgres::Client;
use pairidaeza_cipher::ContentCipher;
use pairidaezad_storage::ListKeyringsAfter;

use crate::Result;

/// How many keyrings one maintenance page reads.
const PAGE: i64 = 500;

/// The keyrings of every space: whether the configured master key opens them, and their data key versions.
#[derive(Debug)]
pub struct KeyService<'a> {
  client: &'a Client,
  cipher: &'a ContentCipher,
}

impl<'a> KeyService<'a> {
  /// Construct a key service without accessing the database.
  pub fn new(client: &'a Client, cipher: &'a ContentCipher) -> Self {
    Self { client, cipher }
  }
}

impl KeyService<'_> {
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

  /// Wrap again, under the master key version that wraps new data keys, every space data key that an older version wraps, so the
  /// old master key version can be retired. Answers how many data keys moved.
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

  /// Give every space a new data key version that seals from now on; older versions keep opening until
  /// [`TranscriptService::reseal`](crate::TranscriptService::reseal) moves the values. Answers how many keyrings rotated.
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

  /// The identifiers of every keyring, one page after another.
  async fn each_keyring(&self, mut visit: impl AsyncFnMut(&str) -> Result<()>) -> Result<()> {
    let mut after: Option<String> = None;
    loop {
      let rows = ListKeyringsAfter::builder()
        .after(after.as_deref())
        .page_limit(PAGE)
        .build()
        .query_many(self.client)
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
    Error, Identity, MessageService, TranscriptService,
    test_database::{Database, bot, say, sign_in, test_cipher},
  };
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

  async fn texts(client: &Client, cipher: &ContentCipher, person: &Identity, thread: &str) -> Vec<MessageBlock> {
    MessageService::new(client, cipher, person)
      .page(thread, MessagesQuery::default())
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
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let thread = bot(&mut client, &ada, &ada.space_id, "Bot").await;
    say(&client, &database.cipher, &ada, &thread, "kept").await;

    let only_new = cipher(&database.url, "pairidaeza", &[2]).await;
    assert!(matches!(
      KeyService::new(&client, &only_new).check().await,
      Err(Error::Cipher(CipherError::Keyring(KeyringError::KmsAead(_))))
    ));
    let elsewhere = cipher(&database.url, "elsewhere", &[1]).await;
    assert!(matches!(
      KeyService::new(&client, &elsewhere).check().await,
      Err(Error::Cipher(CipherError::Keyring(KeyringError::KekMismatch(mismatch))))
        if mismatch.keyring.as_str() == format!("space.{}", ada.space_id)
    ));
    let rotating = cipher(&database.url, "pairidaeza", &[1, 2]).await;
    let keys = KeyService::new(&client, &rotating);
    keys.check().await.expect("both master key versions resolve");
    assert_eq!(keys.rewrap().await.expect("rewrap"), 1);
    assert_eq!(keys.rewrap().await.expect("rewrap again"), 0, "nothing left to rewrap");

    let only_new = cipher(&database.url, "pairidaeza", &[2]).await;
    KeyService::new(&client, &only_new)
      .check()
      .await
      .expect("the old master key version is no longer needed");
    assert_eq!(texts(&client, &only_new, &ada.identity, &thread).await, [text("kept")]);
    for cipher in [only_new, elsewhere, rotating] {
      cipher.shutdown().await;
    }
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn resealing_moves_every_message_to_its_spaces_active_key_version(database: &mut Database) {
    let mut client = database.pool.get().await.expect("connection");
    let ada = sign_in(&mut client, "ada").await;
    let thread = bot(&mut client, &ada, &ada.space_id, "Bot").await;
    say(&client, &database.cipher, &ada, &thread, "old").await;
    assert_eq!(KeyService::new(&client, &database.cipher).rotate().await.expect("rotate"), 1);
    say(&client, &database.cipher, &ada, &thread, "new").await;
    assert_eq!(
      sealing_key_ids(&client).await,
      [1, 2],
      "the rotation seals new messages under its version"
    );

    let transcripts = TranscriptService::new(&client, &database.cipher);
    assert_eq!(transcripts.reseal().await.expect("reseal"), 1);
    assert_eq!(transcripts.reseal().await.expect("reseal again"), 0);
    assert_eq!(sealing_key_ids(&client).await, [2, 2]);
    let restarted = test_cipher(&database.url).await;
    assert_eq!(texts(&client, &restarted, &ada.identity, &thread).await, [text("new"), text("old")]);
    restarted.shutdown().await;
  }
}
