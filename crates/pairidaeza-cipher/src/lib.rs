//! Content encryption over per-space and per-user keyrings.
//!
//! [`ContentCipher`] keeps each space's and each user's data keys in a kms-aead-keyring record, wrapped by the configured key provider
//! of `pairidaeza-secrets`, and seals values with AES-256-GCM-SIV under the keyring's active key version. The authenticated data binds
//! each value to its field, row and owner, so a value copied elsewhere does not open. Where the records live is the caller's store.

mod cipher;
mod error;

pub use cipher::{ContentCipher, Keyring, Location, sealed_key_id};
pub use error::{Error, Result};
pub use kms_aead_keyring::{BeaconBits, EntityKind, FieldName, FieldSpec, JsonEncoded, KeyringError};
pub use secret_vault_value::SecretValue;
