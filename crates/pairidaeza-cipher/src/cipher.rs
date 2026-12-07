use std::fmt::{Debug, Formatter, Result as FmtResult};

use kms_aead::{
  AeadAlgorithm, DataEncryptionKey, KmsAeadDecryptionProvider, KmsAeadEncryptionProvider, Plaintext, backends::AwsLc, formats::Randomized,
};
use kms_aead_keyring::{
  Encrypted, EntityId, EntityKind, FieldAad, FieldName, FieldSpec, KeyringAdmin, KeyringAlgorithms, KeyringId, KeyringRegistry,
  KeyringRegistryOptions, Purpose,
  store::{KeyringStore, PostgresKeyringStore},
};
use pairidaeza_secrets::Keys;
use secret_vault_value::SecretValue;
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{Error, Result};

/// Where a sealed value is stored. The space selects the keyring; the field, row and owner are authenticated, so a value copied to
/// another row, field or owner fails to open.
#[derive(Clone, Copy, Debug)]
pub struct Location<'a> {
  /// The space whose keyring seals the value.
  pub space_id: &'a str,
  /// The kind of row and the field that hold the value.
  pub field: &'a FieldSpec,
  /// The row's identifier.
  pub row_id: &'a str,
  /// What the row belongs to inside the space, such as its thread.
  pub owner: &'a str,
}

impl Location<'_> {
  fn aad(&self) -> Result<FieldAad> {
    Ok(self.field.aad(&EntityId::try_from(self.row_id)?).with_context(self.owner))
  }
}

/// The keyrings of every space, read from the store `S`, and the key provider that wraps their data keys.
///
/// Each space has one keyring, created the first time the space seals a value. A keyring's record is cached and followed through
/// the store's change signals, and its unwrapped data keys stay in kms-aead's key cache, so sealing and opening make no store or key
/// provider call on the hot path. Deleting a keyring's record, as deleting its space does, makes every value it sealed unreadable.
pub struct ContentCipher<S: KeyringStore = PostgresKeyringStore<MakeRustlsConnect>> {
  registry: KeyringRegistry<S, AwsLc>,
  keys: Keys,
}

impl<S: KeyringStore> Clone for ContentCipher<S> {
  fn clone(&self) -> Self {
    Self {
      registry: self.registry.clone(),
      keys: self.keys.clone(),
    }
  }
}

impl<S: KeyringStore> Debug for ContentCipher<S> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("ContentCipher").field("keys", &self.keys).finish_non_exhaustive()
  }
}

/// The field of the throwaway value [`ContentCipher::check_keyring`] seals.
static PROBE: FieldSpec = FieldSpec::new(EntityKind::from_static("keyring"), FieldName::from_static("probe"));

/// The keyring identifier of a space.
fn space_keyring(space_id: &str) -> Result<KeyringId> {
  Ok(KeyringId::try_from(format!("space.{space_id}"))?)
}

impl<S: KeyringStore> ContentCipher<S> {
  /// The keyrings in `store`, wrapped by `keys`. It does no I/O.
  ///
  /// # Errors
  /// Returns an error when kms-aead refuses its default key cache.
  pub fn new(store: S, keys: Keys) -> Result<Self> {
    Ok(Self {
      registry: KeyringRegistry::new(store, KeyringRegistryOptions::new())?,
      keys,
    })
  }

  /// The administrative handle on a space's keyring, created with an AES-256-GCM-SIV version when the store holds none.
  async fn sealing(&self, space_id: &str) -> Result<KeyringAdmin<S, Keys, AwsLc>> {
    let algorithms = KeyringAlgorithms::new().with_randomized(AeadAlgorithm::Aes256GcmSiv);
    // The library's futures are large; on the heap they leave the caller's stack alone.
    let opened = Box::pin(
      self
        .registry
        .open_or_create(self.keys.clone(), space_keyring(space_id)?, algorithms),
    );
    Ok(opened.await?)
  }

  /// `value` sealed for `location` under its space's active key version.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened or created, or the value does not encode or seal.
  pub async fn seal<T: Plaintext>(&self, location: &Location<'_>, value: &T) -> Result<Vec<u8>> {
    let aad = location.aad()?;
    let keyring = Box::pin(self.sealing(location.space_id)).await?;
    let encryptor = Box::pin(keyring.keyring().encryptor()).await;
    let sealed = Box::pin(encryptor.encrypt(&aad, value)).await?;
    Ok(sealed.into_value())
  }

  /// The value `sealed` holds, read from `location`.
  ///
  /// # Errors
  /// Returns an open error when the value was altered, sits elsewhere than it was sealed for, or its key is gone, and an error
  /// when the bytes are not a sealed value or the keyring cannot be opened.
  pub async fn open<T: Plaintext>(&self, location: &Location<'_>, sealed: Vec<u8>) -> Result<T> {
    let aad = location.aad()?;
    let value = Encrypted::<T, Randomized>::try_from(sealed)?;
    let keyring = Box::pin(self.registry.open(self.keys.clone(), space_keyring(location.space_id)?)).await?;
    Box::pin(keyring.decrypt(&aad, &value)).await.map_err(|source| Error::Open {
      row_id: location.row_id.to_owned(),
      source,
    })
  }

  /// `sealed` sealed again for `location` under its space's active key version, or `None` when it is under that version already.
  ///
  /// # Errors
  /// Returns an error when the value does not open or seal, or the keyring cannot be opened.
  pub async fn reseal<T: Plaintext>(&self, location: &Location<'_>, sealed: Vec<u8>) -> Result<Option<Vec<u8>>> {
    let aad = location.aad()?;
    let value = Encrypted::<T, Randomized>::try_from(sealed)?;
    let keyring = Box::pin(self.sealing(location.space_id)).await?;
    let encryptor = Box::pin(keyring.keyring().encryptor()).await;
    let resealed = Box::pin(encryptor.reencrypt(&aad, &value)).await?;
    Ok(resealed.map(|resealed| resealed.value.into_value()))
  }

  /// Wraps again, under the master key version that wraps new data keys, every data key of the keyring `keyring_id` that an older
  /// version wraps. No value changes. Answers how many data keys moved.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened, a data key does not unwrap or wrap, or the record cannot be written.
  pub async fn rewrap(&self, keyring_id: &str) -> Result<u64> {
    let keyring = Box::pin(self.registry.admin(self.keys.clone(), KeyringId::try_from(keyring_id)?)).await?;
    let moved = Box::pin(keyring.reencrypt_deks())
      .await?
      .into_iter()
      .filter(|moved| moved.previous_kek_version != moved.kek_version)
      .count();
    Ok(u64::try_from(moved).unwrap_or(u64::MAX))
  }

  /// Adds a key version to the keyring `keyring_id` and makes it the one that seals, at once. Values sealed under older versions
  /// keep opening until [`reseal`](Self::reseal) moves them. Another process seals under the new version once its cached record
  /// refreshes.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened, the new data key cannot be wrapped, or the record cannot be written.
  pub async fn rotate(&self, keyring_id: &str) -> Result<()> {
    let keyring = Box::pin(self.registry.admin(self.keys.clone(), KeyringId::try_from(keyring_id)?)).await?;
    let staged = Box::pin(keyring.rotate(Purpose::Randomized)).await?;
    Box::pin(keyring.promote_now(staged)).await?;
    Ok(())
  }

  /// Proves the key provider wraps and unwraps a data key, so that the server refuses to start without its master key.
  ///
  /// # Errors
  /// Returns the key provider's error.
  pub async fn check_wrapping(&self) -> Result<()> {
    let probe = DataEncryptionKey::from(SecretValue::from(vec![0_u8; 32]));
    let wrapped = Box::pin(self.keys.encrypt_data_encryption_key(&probe)).await?;
    Box::pin(self.keys.decrypt_data_encryption_key(&wrapped)).await?;
    Ok(())
  }

  /// Proves, through the keyring library, that the configured master key wraps the keyring `keyring_id` and unwraps its active
  /// data key: opening the keyring compares master keys, and sealing a throwaway value unwraps the active data key.
  ///
  /// # Errors
  /// Returns [`KeyringError::KekMismatch`](kms_aead_keyring::KeyringError::KekMismatch), naming the keyring, when another master
  /// key wraps it, and the key provider's error when its active data key does not unwrap, such as under a master key version that
  /// is no longer configured.
  pub async fn check_keyring(&self, keyring_id: &str) -> Result<()> {
    let aad = PROBE.aad(&EntityId::try_from("probe")?);
    let keyring = Box::pin(self.registry.open(self.keys.clone(), KeyringId::try_from(keyring_id)?)).await?;
    let encryptor = Box::pin(keyring.encryptor()).await;
    Box::pin(encryptor.encrypt(&aad, &SecretValue::from(Vec::new()))).await?;
    Ok(())
  }

  /// Stops following the store's change signals and waits for that work to end. Call it before the last clone is dropped.
  pub async fn shutdown(&self) {
    self.registry.shutdown(None).await;
  }
}

/// The key version identifier that sealed `sealed`.
///
/// # Errors
/// Returns an error when the bytes are not a sealed value.
pub fn sealed_key_id(sealed: &[u8]) -> Result<u32> {
  Ok(Encrypted::<SecretValue, Randomized>::try_from(sealed.to_vec())?.key_id().as_u32())
}

#[cfg(test)]
mod tests {
  use super::*;
  use kms_aead_keyring::{JsonEncoded, testing::MemoryKeyringStore};
  use pairidaeza_secrets::{MasterKeyVersion, SymmetricKeyFormat, memory_secrets};
  use std::num::NonZeroU32;

  static NOTES: FieldSpec = FieldSpec::new(EntityKind::from_static("notes"), FieldName::from_static("body"));

  async fn cipher() -> ContentCipher<MemoryKeyringStore> {
    let secrets = memory_secrets([("master".to_owned(), SecretValue::from(format!("{}=", "A".repeat(43))))]);
    let master = MasterKeyVersion {
      version: NonZeroU32::MIN,
      secret: "master".into(),
    };
    let keys = Keys::local(secrets.as_ref(), "tests", &[master], SymmetricKeyFormat::Base64)
      .await
      .expect("keys");
    ContentCipher::new(MemoryKeyringStore::new(), keys).expect("cipher")
  }

  fn at<'a>(space_id: &'a str, row_id: &'a str, owner: &'a str) -> Location<'a> {
    Location {
      space_id,
      field: &NOTES,
      row_id,
      owner,
    }
  }

  #[tokio::test]
  async fn a_value_opens_only_where_it_was_sealed() {
    let cipher = cipher().await;
    let value = JsonEncoded::new(vec!["kept".to_owned()]);
    let sealed = cipher.seal(&at("space-1", "row-1", "thread-1"), &value).await.expect("seal");
    assert!(!sealed.windows(4).any(|window| window == b"kept"), "sealed at rest");
    assert_eq!(sealed_key_id(&sealed).expect("key id"), 1);

    let opened: JsonEncoded<Vec<String>> = cipher
      .open(&at("space-1", "row-1", "thread-1"), sealed.clone())
      .await
      .expect("open");
    assert_eq!(opened.0, ["kept"]);
    for (why, elsewhere) in [
      ("another row", at("space-1", "row-2", "thread-1")),
      ("another owner", at("space-1", "row-1", "thread-2")),
    ] {
      assert!(
        matches!(
          cipher.open::<JsonEncoded<Vec<String>>>(&elsewhere, sealed.clone()).await,
          Err(Error::Open { .. })
        ),
        "{why}"
      );
    }
    cipher
      .seal(&at("space-2", "row-1", "thread-1"), &value)
      .await
      .expect("another space");
    assert!(
      matches!(
        cipher
          .open::<JsonEncoded<Vec<String>>>(&at("space-2", "row-1", "thread-1"), sealed)
          .await,
        Err(Error::Open { .. })
      ),
      "another space's key"
    );
    assert_eq!(
      cipher
        .reseal::<JsonEncoded<Vec<String>>>(
          &at("space-1", "row-1", "thread-1"),
          cipher.seal(&at("space-1", "row-1", "thread-1"), &value).await.expect("seal")
        )
        .await
        .expect("reseal"),
      None,
      "a value under the active version stays"
    );
    cipher.check_wrapping().await.expect("the master key wraps");
    cipher
      .check_keyring("space.space-1")
      .await
      .expect("the keyring's active data key unwraps");
    cipher.shutdown().await;
  }
}
