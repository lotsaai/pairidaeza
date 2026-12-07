use std::{
  fmt::{Debug, Formatter, Result as FmtResult},
  num::NonZeroU32,
  str::FromStr,
  sync::Arc,
};

use kms_aead::{
  DataEncryptionKey, EncryptedDataEncryptionKey, KekRef, KmsAeadDecryptionProvider, KmsAeadEncryptionProvider, KmsAeadResult,
  backends::AwsLc,
  formats::SymmetricKeyFormat,
  providers::{
    HcVaultTransitKeyRef, HcVaultTransitProvider, HcVaultTransitProviderOptions, HcVaultTransitToken, LocalKek, LocalKekId,
    LocalKekVersion, LocalKmsProvider,
  },
};
use secret_vault::{SecretVaultRef, SecretsSource};
use secret_vault_value::SecretValue;

use crate::{Error, Result};

/// Which key provider wraps data keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyProviderKind {
  /// kms-aead's local KMS: AES-256-GCM in this process under master keys a secrets source holds.
  Local,
  /// OpenBao's (or HashiCorp Vault's) Transit engine, which keeps the master key.
  Transit,
}

impl FromStr for KeyProviderKind {
  type Err = Error;

  fn from_str(text: &str) -> Result<Self> {
    match text {
      "local" => Ok(Self::Local),
      "transit" => Ok(Self::Transit),
      other => Err(Error::UnknownKeyProvider {
        provider: other.to_owned(),
      }),
    }
  }
}

/// A version of the local master key and the name of the secret that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterKeyVersion {
  /// The version; the highest one configured wraps new data keys, and every one unwraps the keys it wrapped.
  pub version: NonZeroU32,
  /// The secret's name in the secrets source.
  pub secret: String,
}

/// The configured key provider, which wraps and unwraps data keys.
#[derive(Clone)]
pub enum Keys {
  /// kms-aead's local KMS, which holds every configured master key version.
  Local(Arc<LocalKmsProvider<AwsLc>>),
  /// A Transit key of OpenBao or HashiCorp Vault.
  Transit(Arc<HcVaultTransitProvider>),
}

impl Debug for Keys {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_tuple("Keys").field(self.kek()).finish()
  }
}

impl Keys {
  /// The local KMS under the KEK id `kek_id`, over the master key `versions` read from `secrets`, each secret holding its 32 bytes
  /// in `format`. The highest version wraps new data keys and every version unwraps.
  ///
  /// # Errors
  /// Returns an error when no version is given, the source fails or lacks a secret, or a secret is not 32 bytes in `format`.
  pub async fn local(
    secrets: &(dyn SecretsSource + Send + Sync),
    kek_id: &str,
    versions: &[MasterKeyVersion],
    format: SymmetricKeyFormat,
  ) -> Result<Self> {
    if versions.is_empty() {
      return Err(Error::NoMasterKeys);
    }
    let refs: Vec<SecretVaultRef> = versions
      .iter()
      .map(|version| SecretVaultRef::new(version.secret.as_str().into()))
      .collect();
    let found = secrets.get_secrets(&refs).await?;
    let keks = versions
      .iter()
      .zip(&refs)
      .map(|(version, secret_ref)| {
        let secret = found.get(secret_ref).ok_or_else(|| Error::MissingSecret {
          name: version.secret.clone(),
        })?;
        Ok(LocalKek::from_secret(
          LocalKekVersion::from(version.version),
          secret.value.clone(),
          format,
        )?)
      })
      .collect::<Result<Vec<_>>>()?;
    Ok(Self::Local(Arc::new(LocalKmsProvider::new(
      LocalKekId::try_from(kek_id.to_owned())?,
      keks,
    )?)))
  }

  /// The Transit key `key` of the engine mounted at `mount` on the server at `address`, authenticating with `token`.
  ///
  /// # Errors
  /// Returns an error for an invalid address, mount, key name or token.
  pub fn transit(address: String, token: SecretValue, mount: String, key: String) -> Result<Self> {
    let options = HcVaultTransitProviderOptions::new(address).with_token(HcVaultTransitToken::try_from(token)?);
    let key_ref = HcVaultTransitKeyRef::new(key).with_mount(mount);
    Ok(Self::Transit(Arc::new(HcVaultTransitProvider::with_options(&key_ref, options)?)))
  }
}

impl KmsAeadEncryptionProvider for Keys {
  fn kek(&self) -> &KekRef {
    match self {
      Self::Local(provider) => provider.kek(),
      Self::Transit(provider) => provider.kek(),
    }
  }

  async fn encrypt_data_encryption_key(&self, dek: &DataEncryptionKey) -> KmsAeadResult<EncryptedDataEncryptionKey> {
    match self {
      Self::Local(provider) => provider.encrypt_data_encryption_key(dek).await,
      // The HTTP client's future is large; on the heap it keeps every caller's future small.
      Self::Transit(provider) => Box::pin(provider.encrypt_data_encryption_key(dek)).await,
    }
  }
}

impl KmsAeadDecryptionProvider for Keys {
  async fn decrypt_data_encryption_key(&self, encrypted_dek: &EncryptedDataEncryptionKey) -> KmsAeadResult<DataEncryptionKey> {
    match self {
      Self::Local(provider) => provider.decrypt_data_encryption_key(encrypted_dek).await,
      Self::Transit(provider) => Box::pin(provider.decrypt_data_encryption_key(encrypted_dek)).await,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use kms_aead::providers::KmsKeyVersion;
  use secret_vault::MockSecretsSource;

  /// 32 bytes of `byte`, as standard base64.
  fn key(byte: u8) -> SecretValue {
    let k: String = match byte {
      0 => format!("{}=", "A".repeat(43)),
      7 => format!("{}Bwc=", "BwcH".repeat(10)),
      _ => unreachable!("only the keys these tests use"),
    };
    SecretValue::from(k)
  }

  fn source(secrets: &[(&str, u8)]) -> MockSecretsSource {
    MockSecretsSource::new(
      secrets
        .iter()
        .map(|(name, byte)| (SecretVaultRef::new((*name).into()), key(*byte)))
        .collect(),
    )
  }

  fn version(version: u32, secret: &str) -> MasterKeyVersion {
    MasterKeyVersion {
      version: NonZeroU32::new(version).expect("non-zero"),
      secret: secret.to_owned(),
    }
  }

  #[tokio::test]
  async fn the_highest_master_key_version_wraps_and_the_older_one_still_unwraps() {
    let secrets = source(&[("old", 0), ("new", 7)]);
    let old = Keys::local(&secrets, "pairidaeza", &[version(1, "old")], SymmetricKeyFormat::Base64)
      .await
      .expect("old");
    let rotated = Keys::local(
      &secrets,
      "pairidaeza",
      &[version(1, "old"), version(2, "new")],
      SymmetricKeyFormat::Base64,
    )
    .await
    .expect("rotated");
    let dek = DataEncryptionKey::from(SecretValue::from(vec![9_u8; 32]));
    let under_old = old.encrypt_data_encryption_key(&dek).await.expect("wrap");
    assert_eq!(under_old.kek_version().map(KmsKeyVersion::as_str), Some("1"));
    assert_eq!(
      rotated.decrypt_data_encryption_key(&under_old).await.expect("unwrap").value(),
      dek.value()
    );
    let under_new = rotated.encrypt_data_encryption_key(&dek).await.expect("wrap");
    assert_eq!(under_new.kek_version().map(KmsKeyVersion::as_str), Some("2"));
    old
      .decrypt_data_encryption_key(&under_new)
      .await
      .expect_err("a provider without version 2 cannot unwrap under it");
  }

  #[tokio::test]
  async fn a_missing_or_malformed_master_key_is_refused() {
    let secrets = source(&[("present", 0)]);
    assert!(matches!(
      Keys::local(&secrets, "pairidaeza", &[], SymmetricKeyFormat::Base64).await,
      Err(Error::NoMasterKeys)
    ));
    assert!(matches!(
      Keys::local(&secrets, "pairidaeza", &[version(1, "absent")], SymmetricKeyFormat::Base64).await,
      Err(Error::Source(_) | Error::MissingSecret { .. })
    ));
    let wrong = MockSecretsSource::new(vec![(SecretVaultRef::new("plain".into()), SecretValue::from("not a key"))]);
    assert!(matches!(
      Keys::local(&wrong, "pairidaeza", &[version(1, "plain")], SymmetricKeyFormat::Base64).await,
      Err(Error::Kms(_))
    ));
  }
}
