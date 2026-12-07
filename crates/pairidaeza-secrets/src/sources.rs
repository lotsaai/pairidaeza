use std::sync::Arc;

use secret_vault::{
  MockSecretsSource, SecretVaultRef, SecretsSource,
  hashicorp::{HashiCorpVaultSource, HashiCorpVaultSourceOptions, HashiCorpVaultToken},
};
use secret_vault_value::SecretValue;

use crate::Result;

/// A secrets source the entrypoint selected from its configuration. Any `secret-vault` source fits, such as a cloud secret manager.
pub type Secrets = Arc<dyn SecretsSource + Send + Sync>;

/// Secrets the entrypoint holds already, such as ones read from its environment, for development and tests.
#[must_use]
pub fn memory_secrets(secrets: impl IntoIterator<Item = (String, SecretValue)>) -> Secrets {
  Arc::new(MockSecretsSource::new(
    secrets
      .into_iter()
      .map(|(name, value)| (SecretVaultRef::new(name.into()), value))
      .collect(),
  ))
}

/// Secrets read from the KV v2 engine mounted at `mount` on the OpenBao or HashiCorp Vault server at `address`, authenticating with
/// `token`. A secret's name is its path under the mount, and its value is the JSON of the version's `data`.
///
/// # Errors
/// Returns an error for an invalid address, mount or token.
pub fn vault_secrets(address: String, token: SecretValue, mount: String) -> Result<Secrets> {
  let options = HashiCorpVaultSourceOptions::new(address)
    .with_token(HashiCorpVaultToken::try_from(token)?)
    .with_mount(mount);
  Ok(Arc::new(HashiCorpVaultSource::with_options(options)?))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{Keys, MasterKeyVersion};
  use kms_aead::{DataEncryptionKey, KmsAeadDecryptionProvider, KmsAeadEncryptionProvider, formats::SymmetricKeyFormat};
  use std::{env, num::NonZeroU32};

  /// The `openbao` mise daemon, as `mise.toml` addresses it.
  fn dev_vault() -> (String, SecretValue) {
    (
      env::var("BAO_ADDR").expect("BAO_ADDR"),
      SecretValue::from(env::var("BAO_TOKEN").expect("BAO_TOKEN")),
    )
  }

  #[tokio::test]
  async fn the_development_master_key_wraps_keys_from_the_openbao_daemon() {
    let (address, token) = dev_vault();
    let secrets = vault_secrets(address, token, "secret".into()).expect("source");
    let master = MasterKeyVersion {
      version: NonZeroU32::MIN,
      secret: "pairidaeza/master-key".into(),
    };
    let keys = Keys::local(secrets.as_ref(), "pairidaeza", &[master], SymmetricKeyFormat::Jwk)
      .await
      .expect("the key `secrets:prepare` creates, as an oct JWK");
    let dek = DataEncryptionKey::from(SecretValue::from(vec![3_u8; 32]));
    let wrapped = keys.encrypt_data_encryption_key(&dek).await.expect("wrap");
    assert_eq!(
      keys.decrypt_data_encryption_key(&wrapped).await.expect("unwrap").value(),
      dek.value()
    );

    let missing = MasterKeyVersion {
      version: NonZeroU32::MIN,
      secret: "pairidaeza/no-such-key".into(),
    };
    let (address, token) = dev_vault();
    let secrets = vault_secrets(address, token, "secret".into()).expect("source");
    Keys::local(secrets.as_ref(), "pairidaeza", &[missing], SymmetricKeyFormat::Jwk)
      .await
      .expect_err("a master key the store does not hold");
  }

  #[tokio::test]
  async fn a_transit_key_of_the_openbao_daemon_wraps_and_unwraps() {
    let (address, token) = dev_vault();
    let keys = Keys::transit(address.clone(), token, "transit".into(), "pairidaeza-keys".into()).expect("provider");
    let dek = DataEncryptionKey::from(SecretValue::from(vec![5_u8; 32]));
    let wrapped = keys
      .encrypt_data_encryption_key(&dek)
      .await
      .expect("the key `secrets:prepare` creates");
    assert!(wrapped.value().starts_with(b"vault:v"), "Transit ciphertext");
    assert_eq!(
      keys.decrypt_data_encryption_key(&wrapped).await.expect("unwrap").value(),
      dek.value()
    );

    let intruder = Keys::transit(
      address,
      SecretValue::from("not-the-token"),
      "transit".into(),
      "pairidaeza-keys".into(),
    )
    .expect("provider");
    intruder
      .decrypt_data_encryption_key(&wrapped)
      .await
      .expect_err("another token cannot unwrap");
  }
}
