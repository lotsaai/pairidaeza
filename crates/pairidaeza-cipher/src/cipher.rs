use std::{
  fmt::{Debug, Formatter, Result as FmtResult},
  pin::Pin,
};

use kms_aead::{
  AeadAlgorithm, BeaconAlgorithm, DataEncryptionKey, KmsAeadDecryptionProvider, KmsAeadEncryptionProvider, Plaintext, backends::AwsLc,
  formats::Randomized,
};
use kms_aead_keyring::{
  Beacon, Encrypted, EntityId, EntityKind, FieldAad, FieldName, FieldSpec, KeyAlgorithm, KeyVersion, KeyVersionState, KeyringAdmin,
  KeyringAlgorithms, KeyringError, KeyringId, KeyringRegistry, KeyringRegistryOptions, Purpose, Transition,
  store::{KeyringStore, PostgresKeyringStore},
};
use pairidaeza_secrets::Keys;
use secret_vault_value::SecretValue;
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{Error, Result};

/// The keyring that seals a value: a space's, for content inside the space; a user's, for values that follow the user; an
/// organization's, for values the organization shares with its members; or the deployment's, for values its admins set for everyone.
#[derive(Clone, Copy, Debug)]
pub enum Keyring<'a> {
  /// The keyring of the space with this identifier.
  Space(&'a str),
  /// The keyring of the user with this identifier.
  User(&'a str),
  /// The keyring of the organization with this identifier.
  Organization(&'a str),
  /// The deployment's own keyring.
  Deployment,
}

impl Keyring<'_> {
  /// The keyring's identifier in the store: `space.<id>`, `user.<id>`, `organization.<id>` or `deployment`.
  fn id(self) -> Result<KeyringId> {
    let id = match self {
      Self::Space(id) => format!("space.{id}"),
      Self::User(id) => format!("user.{id}"),
      Self::Organization(id) => format!("organization.{id}"),
      Self::Deployment => "deployment".to_owned(),
    };
    Ok(KeyringId::try_from(id)?)
  }
}

/// Where a sealed value is stored. The keyring seals it; the field, row and owner are authenticated, so a value copied to another
/// row, field or owner fails to open.
#[derive(Clone, Copy, Debug)]
pub struct Location<'a> {
  /// The keyring that seals the value.
  pub keyring: Keyring<'a>,
  /// The kind of row and the field that hold the value.
  pub field: &'a FieldSpec,
  /// The row's identifier.
  pub row_id: &'a str,
  /// What the row belongs to inside its keyring's scope, such as its thread or its user.
  pub owner: &'a str,
}

impl Location<'_> {
  fn aad(&self) -> Result<FieldAad> {
    Ok(self.field.aad(&EntityId::try_from(self.row_id)?).with_context(self.owner))
  }
}

/// The keyrings of every space and every user, read from the store `S`, and the key provider that wraps their data keys.
///
/// Each space and each user has one keyring, created the first time it seals a value. A keyring's record is cached and followed
/// through the store's change signals, and its unwrapped data keys stay in kms-aead's key cache, so sealing and opening make no store
/// or key provider call on the hot path. Deleting a keyring's record, as deleting its space or user does, makes every value it sealed
/// unreadable.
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

/// `future`, boxed as a `Send` future. The keyring library's administrative and beacon futures borrow through closures, and a caller
/// that must prove its own future `Send` for every lifetime (an axum handler, a spawned task) cannot prove theirs; proving it here,
/// at one lifetime, settles it.
fn sendable<'a, F: Future + Send + 'a>(future: F) -> Pin<Box<dyn Future<Output = F::Output> + Send + 'a>> {
  Box::pin(future)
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

  /// The administrative handle on a keyring, created with an AES-256-GCM-SIV version and an HMAC-SHA256 beacon version when the
  /// store holds none.
  async fn sealing(&self, keyring: Keyring<'_>) -> Result<KeyringAdmin<S, Keys, AwsLc>> {
    let algorithms = KeyringAlgorithms::new()
      .with_randomized(AeadAlgorithm::Aes256GcmSiv)
      .with_beacon(BeaconAlgorithm::HmacSha256);
    // The library's futures are large; on the heap they leave the caller's stack alone.
    let opened = Box::pin(self.registry.open_or_create(self.keys.clone(), keyring.id()?, algorithms));
    Ok(opened.await?)
  }

  /// `value` sealed for `location` under its keyring's active key version.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened or created, or the value does not encode or seal.
  pub async fn seal<T: Plaintext>(&self, location: &Location<'_>, value: &T) -> Result<Vec<u8>> {
    let aad = location.aad()?;
    let keyring = Box::pin(self.sealing(location.keyring)).await?;
    let encryptor = Box::pin(keyring.keyring().encryptor()).await;
    let sealed = Box::pin(encryptor.encrypt(&aad, value)).await?;
    Ok(sealed.into_value())
  }

  /// Gives the keyring `keyring_id` an active beacon version when it has none, staged and promoted at once, and answers whether it
  /// added one. Keyrings are created with one; a keyring created before beacons has none until this runs. When another process staged
  /// or promoted it first, its version is the one kept.
  ///
  /// The library's administrative futures cannot be proven `Send` for every lifetime, so this runs at startup, not from a request.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened, the new key cannot be wrapped, or the record cannot be written.
  pub async fn add_beacon_version(&self, keyring_id: &str) -> Result<bool> {
    let admin = Box::pin(self.registry.admin(self.keys.clone(), KeyringId::try_from(keyring_id)?)).await?;
    let (active, pending) = {
      let record = admin.keyring().record();
      (
        record.active(Purpose::Beacon).is_some(),
        record.pending(Purpose::Beacon).map(KeyVersion::id),
      )
    };
    if active {
      return Ok(false);
    }
    let staged = match pending {
      Some(pending) => pending,
      None => match Box::pin(admin.change_algorithm(KeyAlgorithm::Beacon(BeaconAlgorithm::HmacSha256))).await {
        Ok(staged) => staged,
        Err(KeyringError::InvalidTransition(pending)) if pending.transition == Transition::Rotate => pending.key_id,
        Err(error) => return Err(error.into()),
      },
    };
    match Box::pin(admin.promote_now(staged)).await {
      Ok(_) => Ok(true),
      Err(KeyringError::InvalidTransition(promoted)) if promoted.from == KeyVersionState::Active => Ok(false),
      Err(error) => Err(error.into()),
    }
  }

  /// The beacon of each of `values` in `field`, under the active beacon version of the space's keyring, as the bytes to store. The
  /// keyring is created, with a beacon version, when the space has none.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened or created, it has no beacon version (see
  /// [`add_beacon_version`](Self::add_beacon_version)), or a value does not encode.
  pub async fn beacons<T: Plaintext>(&self, space_id: &str, field: &FieldSpec, values: &[T]) -> Result<Vec<Vec<u8>>> {
    let admin = Box::pin(self.sealing(Keyring::Space(space_id))).await?;
    let encryptor = Box::pin(admin.keyring().encryptor()).await;
    let mut beacons = Vec::with_capacity(values.len());
    for value in values {
      beacons.push(sendable(encryptor.beacon(field, value)).await?.into_value());
    }
    Ok(beacons)
  }

  /// The beacon of `value` in `field` under every readable beacon version of the space's keyring, newest first: the probes that
  /// find values whose beacons were computed before a beacon rotation as well as after. A space without a keyring has none.
  ///
  /// # Errors
  /// Returns an error when the keyring cannot be opened, the value does not encode, or a version's key does not unwrap.
  pub async fn beacon_probes<T: Plaintext>(&self, space_id: &str, field: &FieldSpec, value: &T) -> Result<Vec<Vec<u8>>> {
    let keyring = match Box::pin(self.registry.open(self.keys.clone(), Keyring::Space(space_id).id()?)).await {
      Ok(keyring) => keyring,
      Err(KeyringError::RecordMissing(_)) => return Ok(Vec::new()),
      Err(error) => return Err(error.into()),
    };
    let probes = sendable(keyring.beacon_probes(field, value)).await?;
    Ok(probes.into_iter().map(Beacon::into_value).collect())
  }

  /// The value `sealed` holds, read from `location`.
  ///
  /// # Errors
  /// Returns an open error when the value was altered, sits elsewhere than it was sealed for, or its key is gone, and an error
  /// when the bytes are not a sealed value or the keyring cannot be opened.
  pub async fn open<T: Plaintext>(&self, location: &Location<'_>, sealed: Vec<u8>) -> Result<T> {
    let aad = location.aad()?;
    let value = Encrypted::<T, Randomized>::try_from(sealed)?;
    let keyring = Box::pin(self.registry.open(self.keys.clone(), location.keyring.id()?)).await?;
    Box::pin(keyring.decrypt(&aad, &value)).await.map_err(|source| Error::Open {
      row_id: location.row_id.to_owned(),
      source,
    })
  }

  /// `sealed` sealed again for `location` under its keyring's active key version, or `None` when it is under that version already.
  ///
  /// # Errors
  /// Returns an error when the value does not open or seal, or the keyring cannot be opened.
  pub async fn reseal<T: Plaintext>(&self, location: &Location<'_>, sealed: Vec<u8>) -> Result<Option<Vec<u8>>> {
    let aad = location.aad()?;
    let value = Encrypted::<T, Randomized>::try_from(sealed)?;
    let keyring = Box::pin(self.sealing(location.keyring)).await?;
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
      keyring: Keyring::Space(space_id),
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

  #[tokio::test]
  async fn equal_values_share_a_beacon_in_one_space_only() {
    let cipher = cipher().await;
    let words = ["pelican".to_owned(), "pelican".to_owned(), "heron".to_owned()];
    let first = cipher.beacons("space-1", &NOTES, &words).await.expect("beacons");
    let again = cipher.beacons("space-1", &NOTES, &words[..1]).await.expect("beacons again");
    let elsewhere = cipher.beacons("space-2", &NOTES, &words[..1]).await.expect("another space");
    assert_eq!(first[0], first[1], "equal values in one space");
    assert_ne!(first[0], first[2], "different values");
    assert_eq!(again[0], first[0], "a later call agrees");
    assert_ne!(elsewhere[0], first[0], "another space's key");
    assert_eq!(
      cipher.beacon_probes("space-1", &NOTES, &words[0]).await.expect("probes"),
      [first[0].clone()]
    );
    assert!(
      cipher
        .beacon_probes("space-3", &NOTES, &words[0])
        .await
        .expect("probes of a space without a keyring")
        .is_empty()
    );
    cipher.shutdown().await;
  }

  #[tokio::test]
  async fn a_keyring_made_before_beacons_gains_a_beacon_version() {
    let cipher = cipher().await;
    let id = Keyring::Space("space-1").id().expect("keyring id");
    let algorithms = KeyringAlgorithms::new().with_randomized(AeadAlgorithm::Aes256GcmSiv);
    let old = cipher
      .registry
      .create(cipher.keys.clone(), id.clone(), algorithms)
      .await
      .expect("a keyring without beacons");
    assert!(old.keyring().record().active(Purpose::Beacon).is_none());
    let sealed = cipher
      .seal(&at("space-1", "row-1", "thread-1"), &JsonEncoded::new("kept".to_owned()))
      .await
      .expect("seal");

    assert!(
      cipher.beacons("space-1", &NOTES, &["pelican".to_owned()]).await.is_err(),
      "no beacon version to compute under"
    );
    let keyring = id.to_string();
    assert!(cipher.add_beacon_version(&keyring).await.expect("add a beacon version"));
    assert!(!cipher.add_beacon_version(&keyring).await.expect("add again"), "once is enough");
    let beacon = cipher.beacons("space-1", &NOTES, &["pelican".to_owned()]).await.expect("beacon");
    let record = cipher.registry.open(cipher.keys.clone(), id).await.expect("open").record();
    assert!(record.active(Purpose::Beacon).is_some(), "the keyring has a beacon version now");
    assert_eq!(
      cipher
        .beacon_probes("space-1", &NOTES, &"pelican".to_owned())
        .await
        .expect("probes"),
      beacon
    );
    let opened: JsonEncoded<String> = cipher
      .open(&at("space-1", "row-1", "thread-1"), sealed)
      .await
      .expect("values sealed before still open");
    assert_eq!(opened.0, "kept");
    cipher.shutdown().await;
  }

  #[tokio::test]
  async fn probes_find_a_beacon_made_before_a_beacon_rotation() {
    let cipher = cipher().await;
    let word = "pelican".to_owned();
    let before = cipher
      .beacons("space-1", &NOTES, std::slice::from_ref(&word))
      .await
      .expect("beacon");
    let admin = cipher
      .registry
      .admin(cipher.keys.clone(), Keyring::Space("space-1").id().expect("keyring id"))
      .await
      .expect("admin");
    let staged = admin.rotate(Purpose::Beacon).await.expect("rotate");
    admin.promote_now(staged).await.expect("promote");

    let after = cipher
      .beacons("space-1", &NOTES, std::slice::from_ref(&word))
      .await
      .expect("beacon after");
    assert_ne!(after, before, "the new version computes another beacon");
    let probes = cipher.beacon_probes("space-1", &NOTES, &word).await.expect("probes");
    assert_eq!(probes, [after[0].clone(), before[0].clone()], "newest first, the old one kept");
    cipher.shutdown().await;
  }
}
